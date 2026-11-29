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
