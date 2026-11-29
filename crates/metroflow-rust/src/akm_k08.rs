//! K08: actual K07 tail observations -> finite information -> legal suffix -> lagged LUTI.
use crate::{
    akm_d07::g07::{access_score, AccessScore},
    causal::{
        Channel, DecisionObservation, InfoState, Information, Key, Observation, Prior, Report,
    },
    causal_routing::{
        Boundary, Commitment, Decision, Link, Preference, Routing, State as RouteState,
    },
    core_error::CoreResult,
    lagged_growth::{Accessibility, Block, Entry, Growth, GrowthState, Move, Site},
};
use metroflow_headless::akm3::dynamic_carriers::{self as road, Input, LinkPassage, PassagePolicy};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::Instant,
};
type Result<T> = std::result::Result<T, String>;
const HZ: u64 = 32;
const Q: u64 = 16_000_000_000;
const SCALE: f64 = 120.;
const CUTOFF: u32 = 100;
const END: u64 = 260;
const SLOW: u64 = 300;
const LIMIT: f64 = 70.;
const ID: &str = "akm3-k08-causal-passage-luti-v0";
const MEASURE: &str = "completed last-rank link passage seconds";
fn core<T>(r: CoreResult<T>) -> Result<T> {
    r.map_err(|e| e.to_string())
}
fn sha<T: Serialize>(x: &T) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(x).map_err(|e| e.to_string())?)
    ))
}
fn xy(node: &str) -> Result<[f64; 2]> {
    Ok(match node {
        "O" => [0., 0.],
        "X" => [40., 0.],
        "A" => [60., 0.],
        "D" => [80., 0.],
        "Z" => [40., -40.],
        "B" => [60., 50.],
        _ => return Err("unknown authored sensor node".into()),
    })
}
fn key(id: &str) -> Key {
    Key {
        kind: "link".into(),
        id: id.into(),
        class: "car".into(),
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum InfoArm {
    Fixed,
    Wide,
    Narrow,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum CacheMode {
    Cached,
    Rebuilt,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Choice {
    pub run: usize,
    pub edge: usize,
    pub tick: u64,
    pub prior_path: Vec<usize>,
    pub selected: Vec<usize>,
    pub observation: DecisionObservation,
    pub decision: Decision,
    pub quantile: f64,
}
struct Policy {
    arm: InfoArm,
    cache: CacheMode,
    version: String,
    links: Vec<Link>,
    turns: Vec<(String, String)>,
    model: Routing,
    rs: RouteState,
    info: Information,
    is: InfoState,
    pending: Vec<Report>,
    reports: Vec<Report>,
    choices: Vec<Choice>,
    builds: u64,
}
fn create_routing(links: &[Link], turns: &[(String, String)], version: &str) -> Result<Routing> {
    core(Routing::new(
        links.to_vec(),
        turns.to_vec(),
        version,
        3,
        1000,
        1000,
        1000,
        16,
    ))
}
impl Policy {
    fn new(
        x: &Input,
        turns: &BTreeSet<(usize, usize)>,
        arm: InfoArm,
        cache: CacheMode,
        version: &str,
    ) -> Result<Self> {
        let links = x
            .edges
            .iter()
            .map(|e| Link {
                id: e.id.clone(),
                tail: x.stops[e.from].clone(),
                head: x.stops[e.to].clone(),
                length_m: e.length_m as f64,
                toll_units: 0.,
            })
            .collect::<Vec<_>>();
        let turns = turns
            .iter()
            .map(|&(a, b)| (x.edges[a].id.clone(), x.edges[b].id.clone()))
            .collect::<Vec<_>>();
        let model = create_routing(&links, &turns, version)?;
        let priors = links
            .iter()
            .map(|l| Prior {
                key: key(&l.id),
                seconds: l.length_m / 10.,
                version: format!("{}:declared-free", model.graph_id),
                measure: MEASURE.into(),
            })
            .collect::<Vec<_>>();
        let channels = vec![Channel {
            id: "tail-report".into(),
            kind: "direct".into(),
            coverage: priors.iter().map(|p| p.key.clone()).collect(),
            radius_m: if arm == InfoArm::Narrow { 5. } else { 1000. },
            latency_s: 2.,
            propagation_mps: 100.,
            max_age_s: 180.,
        }];
        let info = core(Information::new(priors, channels, 1000))?;
        let rs = model.initial();
        let is = info.initial();
        Ok(Self {
            arm,
            cache,
            version: version.into(),
            links,
            turns,
            model,
            rs,
            info,
            is,
            pending: vec![],
            reports: vec![],
            choices: vec![],
            builds: 1,
        })
    }
}
impl PassagePolicy for Policy {
    fn observe(&mut self, x: &Input, p: &LinkPassage) -> Result<()> {
        if p.exited <= p.entered {
            return Err("nonpositive actual observation".into());
        }
        let edge = &x.edges[p.edge];
        let report = Report {
            channel: "tail-report".into(),
            observation: Observation {
                key: key(&edge.id),
                seconds: (p.exited - p.entered) as f64 / HZ as f64,
                stamp_s: p.exited as f64 / HZ as f64,
                start_s: p.entered as f64 / HZ as f64,
                end_s: p.exited as f64 / HZ as f64,
                mass_veh: 1.,
                sensor_xy: xy(&x.stops[edge.to])?,
                source: "completed_K08_tail".into(),
                version: self.model.graph_id.clone(),
                population: x.trips[p.run].id.clone(),
                measure: MEASURE.into(),
            },
        };
        core(report.observation.validate())?;
        self.pending.push(report.clone());
        self.reports.push(report);
        Ok(())
    }
    fn choose(
        &mut self,
        x: &Input,
        run: usize,
        edge: usize,
        tick: u64,
        current: &[usize],
    ) -> Result<Option<Vec<usize>>> {
        if self.arm == InfoArm::Fixed
            || x.stops[x.edges[edge].to] != "X"
            || !x.trips[run].id.ends_with("-out")
            || x.trips[run].id == "r000-out"
        {
            return Ok(None);
        }
        let now = tick as f64 / HZ as f64;
        self.is = core(
            self.info
                .advance(&self.is, now, &std::mem::take(&mut self.pending)),
        )?;
        let snapshot = core(self.info.observe(&self.is, xy("X")?, "en_route"))?;
        if self.cache == CacheMode::Rebuilt {
            let rebuilt = create_routing(&self.links, &self.turns, &self.version)?;
            if rebuilt.graph_id != self.model.graph_id {
                return Err("graph rebuild changed identity".into());
            }
            self.model = rebuilt;
            self.rs = self.model.initial();
            self.builds += 1;
        }
        let pos = current
            .iter()
            .position(|&i| i == edge)
            .ok_or("boundary path absent")?;
        let current_commit = Commitment {
            graph_id: self.model.graph_id.clone(),
            links: current.iter().map(|&i| x.edges[i].id.clone()).collect(),
            position: pos,
        };
        let boundary = Boundary {
            time_s: now,
            node: "X".into(),
            incoming: Some(x.edges[edge].id.clone()),
        };
        let pref = Preference {
            class: "car".into(),
            purpose: "activity".into(),
            time_weight: 1.,
            distance_s_per_m: 0.,
            money_s_per_unit: 0.,
            logit_scale_s: 1.,
            path_size_beta: 1.,
        };
        let (rs, decision) = core(self.model.decide(
            &self.rs,
            &snapshot,
            &boundary,
            &pref,
            &x.stops[x.trips[run].to],
            Some(&current_commit),
            &[],
        ))?;
        self.rs = rs;
        if decision.alternatives.is_empty() {
            return Err(format!(
                "no legal K08 route alternative: {}",
                decision.status
            ));
        }
        let mut cum = 0.;
        let selected = decision
            .alternatives
            .iter()
            .find(|a| {
                cum += a.probability;
                cum >= 0.5
            })
            .unwrap_or(decision.alternatives.last().unwrap());
        let chosen = selected
            .commitment
            .links
            .iter()
            .map(|id| {
                x.edges
                    .iter()
                    .position(|e| &e.id == id)
                    .ok_or("unknown committed link".into())
            })
            .collect::<Result<Vec<_>>>()?;
        self.choices.push(Choice {
            run,
            edge,
            tick,
            prior_path: current.to_vec(),
            selected: chosen.clone(),
            observation: snapshot,
            decision,
            quantile: 0.5,
        });
        Ok(Some(chosen))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Resident {
    pub id: u64,
    pub home: String,
}
fn initial_residents() -> Vec<Resident> {
    (0..6)
        .map(|id| Resident {
            id,
            home: if id < 4 { "O" } else { "Z" }.into(),
        })
        .collect()
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub bypass: bool,
    pub recurring: bool,
    pub information: InfoArm,
}
fn make_input(residents: &[Resident], cfg: Config) -> Result<(Input, BTreeSet<(usize, usize)>)> {
    if residents.is_empty()
        || residents.len() > 16
        || residents
            .iter()
            .any(|r| r.id > 19 || !matches!(r.home.as_str(), "O" | "Z"))
        || residents
            .iter()
            .map(|r| r.id)
            .collect::<BTreeSet<_>>()
            .len()
            != residents.len()
    {
        return Err("authored population outside schedule domain".into());
    }
    let stops = ["O", "X", "A", "D", "Z", "B"].map(str::to_owned).to_vec();
    let mut edges = vec![];
    for (id, from, to, length_m) in [
        ("OX", 0, 1, 40),
        ("ZX", 4, 1, 40),
        ("XA", 1, 2, 20),
        ("AD", 2, 3, 20),
        ("DX", 3, 1, 40),
        ("XO", 1, 0, 40),
        ("XZ", 1, 4, 40),
        ("XB", 1, 5, 60),
        ("BD", 5, 3, 60),
    ]
    .into_iter()
    .take(if cfg.bypass { 9 } else { 7 })
    {
        edges.push(road::Edge {
            id: id.into(),
            from,
            to,
            length_m,
            original_length_bits: None,
        });
    }
    let mut turns = BTreeSet::from([(0, 2), (1, 2), (2, 3), (4, 5), (4, 6)]);
    if cfg.bypass {
        turns.extend([(0, 7), (1, 7), (7, 8)]);
    }
    let mut trips = vec![];
    let mut people = vec![];
    let mut vehicle_ids = vec![];
    for (i, r) in residents.iter().enumerate() {
        let o = r.home == "O";
        let from = if o { 0 } else { 4 };
        let depart = if r.id == 0 { 0 } else { 60 + 2 * r.id };
        let home = 170 + 2 * r.id;
        if depart >= CUTOFF as u64 || home + 20 >= END {
            return Err("resident schedule outside horizon".into());
        }
        let id = format!("r{:03}", r.id);
        vehicle_ids.push(id.clone());
        let out = trips.len();
        trips.push(road::Trip {
            id: format!("{id}-out"),
            vehicle: i,
            class: road::Class::Car,
            path: vec![if o { 0 } else { 1 }, 2, 3],
            from,
            to: 3,
            depart: depart * HZ,
            seats_q: Q,
            cargo_g: 0,
            enabled: true,
        });
        trips.push(road::Trip {
            id: format!("{id}-home"),
            vehicle: i,
            class: road::Class::Car,
            path: vec![4, if o { 5 } else { 6 }],
            from: 3,
            to: from,
            depart: home * HZ,
            seats_q: Q,
            cargo_g: 0,
            enabled: true,
        });
        people.push(road::Person {
            id: id.clone(),
            class: road::Class::Car,
            q: Q,
            legs: vec![
                road::Leg {
                    rides: vec![out],
                    release: depart * HZ,
                    access_in: 0,
                    access_out: HZ,
                    dwell_before: 0,
                },
                road::Leg {
                    rides: vec![out + 1],
                    release: home * HZ,
                    access_in: 0,
                    access_out: HZ,
                    dwell_before: 5 * HZ,
                },
            ],
        });
    }
    let mut incidents = vec![road::Incident {
        edge: 3,
        from: 0,
        until: 50 * HZ,
    }];
    if cfg.recurring {
        incidents.push(road::Incident {
            edge: 3,
            from: 60 * HZ,
            until: 120 * HZ,
        });
    }
    Ok((
        Input {
            name: "k08-authored-connected-city".into(),
            absolute_start: 0,
            horizon: END * HZ,
            step: 4,
            stops,
            edges,
            vehicle_ids,
            trips,
            people,
            cargo: vec![],
            incidents,
            original_source_sha256: None,
            original_registry_sha256: None,
            original_bus_unassessed_trip_q: 0,
            original_cargo_unassessed_g: 0,
        },
        turns,
    ))
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Metrics {
    pub outward: AccessScore,
    pub chains_cutoff: usize,
    pub chains_end: usize,
    pub end_completed_legs: usize,
}
fn metrics(
    residents: &[Resident],
    input: &Input,
    p: &road::Physical,
    block: Option<&str>,
) -> Result<Metrics> {
    let ids = residents
        .iter()
        .enumerate()
        .filter(|(_, r)| block.is_none_or(|b| b == r.home))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    if ids.is_empty() {
        return Err("empty access support".into());
    }
    let births = ids
        .iter()
        .map(|&i| (input.trips[2 * i].depart / HZ) as u32)
        .collect::<Vec<_>>();
    let done = ids
        .iter()
        .map(|&i| p.people[i].completed.first().map(|&t| t as f64 / HZ as f64))
        .collect::<Vec<_>>();
    let score = core(access_score(ids.len(), &births, &done, CUTOFF))?;
    let chains_cutoff = ids
        .iter()
        .filter(|&&i| {
            p.people[i]
                .completed
                .get(1)
                .is_some_and(|&t| t <= CUTOFF as u64 * HZ)
        })
        .count();
    let chains_end = ids
        .iter()
        .filter(|&&i| p.people[i].completed.len() == 2)
        .count();
    let end_completed_legs = ids.iter().map(|&i| p.people[i].completed.len()).sum();
    Ok(Metrics {
        outward: score,
        chains_cutoff,
        chains_end,
        end_completed_legs,
    })
}
struct Epoch {
    raw: Value,
    metrics: BTreeMap<String, Metrics>,
    quiescent: bool,
    graph_id: String,
    wall_s: f64,
    graph_builds: u64,
}
fn epoch(residents: &[Resident], cfg: Config, cache: CacheMode, version: &str) -> Result<Epoch> {
    let begin = Instant::now();
    let (x, turns) = make_input(residents, cfg)?;
    let mut policy = Policy::new(&x, &turns, cfg.information, cache, version)?;
    let r = road::execute_routed(&x, &turns, &mut policy)?;
    let mut ms = BTreeMap::new();
    ms.insert("ALL".into(), metrics(residents, &x, &r.physical, None)?);
    for b in ["O", "Z"] {
        ms.insert(b.into(), metrics(residents, &x, &r.physical, Some(b))?);
    }
    let mut total_out_ticks = 0u64;
    let mut all_completed = true;
    for (i, person) in r.physical.people.iter().enumerate() {
        if let Some(&t) = person.completed.first() {
            total_out_ticks = total_out_ticks
                .checked_add(t - x.trips[2 * i].depart)
                .ok_or("outward elapsed overflow")?;
        } else {
            all_completed = false;
        }
    }
    let end_ready = r.quiescent
        && r.physical.people.iter().all(|p| p.completed.len() == 2)
        && r.physical
            .vehicles
            .iter()
            .zip(residents)
            .all(|(v, o)| v.active.is_none() && v.at.is_some_and(|i| x.stops[i] == o.home));
    let graph = policy.model.graph_id.clone();
    let graph_builds = policy.builds;
    let raw = json!({"config":cfg,"version":version,"residents":residents,"graph_id":graph,"turns":turns,"input":r.input,"final_input":r.final_input,
 "physical":r.physical,"work":r.work,"passages":r.passages,"changes":r.changes,"reports":policy.reports,"choices":policy.choices,"metrics":ms,
 "quiescent":r.quiescent,"end_ready":end_ready,"all_outward_completed":all_completed,"total_outward_elapsed_ticks":total_out_ticks,
 "graph_builds":graph_builds,"cache_hits":policy.rs.hits,"cache_misses":policy.rs.misses});
    Ok(Epoch {
        raw,
        metrics: ms,
        quiescent: end_ready,
        graph_id: graph,
        wall_s: begin.elapsed().as_secs_f64(),
        graph_builds,
    })
}
fn cfg(bypass: bool, recurring: bool, information: InfoArm) -> Config {
    Config {
        bypass,
        recurring,
        information,
    }
}
fn pairs() -> [(&'static str, Config); 6] {
    [
        ("NoBypassFixed", cfg(false, true, InfoArm::Fixed)),
        ("BypassFixed", cfg(true, true, InfoArm::Fixed)),
        ("BypassWide", cfg(true, true, InfoArm::Wide)),
        ("BypassNarrow", cfg(true, true, InfoArm::Narrow)),
        ("StaleFixed", cfg(true, false, InfoArm::Fixed)),
        ("StaleWide", cfg(true, false, InfoArm::Wide)),
    ]
}
fn pair_rows(cache: CacheMode) -> Result<Vec<Value>> {
    pairs()
        .iter()
        .map(|(name, c)| {
            let e = epoch(
                &initial_residents(),
                *c,
                cache,
                if c.bypass {
                    "paired-bypass-v1"
                } else {
                    "paired-base-v1"
                },
            )?;
            Ok(json!({"name":name,"epoch":e.raw}))
        })
        .collect()
}
#[cfg(test)]
mod paired_tests {
    use super::*;
    #[test]
    fn actual_causal_route_harm_and_gain() {
        let rows = pair_rows(CacheMode::Cached).unwrap();
        let out = |i: usize| {
            rows[i]["epoch"]["total_outward_elapsed_ticks"]
                .as_u64()
                .unwrap()
        };
        let changes = |i: usize| rows[i]["epoch"]["changes"].as_array().unwrap().len();
        assert!(changes(2) > 0 && changes(5) > 0 && changes(3) == 0);
        assert!(
            out(2) < out(1),
            "recurrent wide {:?} fixed {:?}",
            out(2),
            out(1)
        );
        assert!(
            out(5) > out(4),
            "stale wide {:?} fixed {:?}",
            out(5),
            out(4)
        );
        assert!(rows.iter().all(|r| r["epoch"]["end_ready"] == true));
    }
}
