//! AKM4 existing E4, same E3 context, K07 actual whole-span policy consumer.
use crate::causal::{
    Channel, DecisionObservation, InfoState, Information, Key, Observation, Prior, Report,
};
use crate::causal_routing::{
    Boundary, Commitment, Decision, Link, Preference, Routing, State as RouteState,
};
use crate::core_error::CoreResult;
use metroflow_headless::akm3::dynamic_carriers::connected_scale::coupled_day::{
    e4_context, e4_observables,
};
use metroflow_headless::akm3::dynamic_carriers::{
    self as road, Class, Input, LinkPassage, PassagePolicy,
};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
type Result<T> = std::result::Result<T, String>;
const HZ: u64 = 32;
const CUTOFF: u64 = 17 * 3600 * HZ;
const ID: &str = "akm4-e4-e3-finite-information-v0";
const MEASURE: &str = "completed car last-rank link passage seconds";
fn core<T>(r: CoreResult<T>) -> Result<T> {
    r.map_err(|e| e.to_string())
}
fn need(b: bool, s: &str) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn sha<T: Serialize>(x: &T) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(x).map_err(|e| e.to_string())?)
    ))
}
fn key(id: &str) -> Key {
    Key {
        kind: "link".into(),
        id: id.into(),
        class: "car".into(),
    }
}
fn xy(n: usize) -> [f64; 2] {
    if n >= 16 {
        [(n - 16) as f64 * 300., 0.]
    } else {
        [(n / 8) as f64 * 300., 100.]
    }
}
fn choose_bypass(u: f64, p: f64) -> bool {
    u < p
}
fn quantile(run: usize) -> f64 {
    ((run as u64 * 2654435761 % 65536) as f64 + 0.5) / 65536.
}
#[derive(Clone, Copy, Debug, Serialize)]
struct Settings {
    radius_m: f64,
    latency_s: f64,
    max_age_s: f64,
    propagation_mps: f64,
    beta: f64,
    theta_s: f64,
    active: bool,
    future: bool,
}
fn settings(arm: &str) -> Result<Settings> {
    let mut s = Settings {
        radius_m: 1000.,
        latency_s: 2.,
        max_age_s: 180.,
        propagation_mps: 100.,
        beta: 1.,
        theta_s: 10.,
        active: true,
        future: false,
    };
    match arm {
        "fixed" => s.active = false,
        "wide" => {}
        "narrow" => s.radius_m = 5.,
        "stale" => {
            s.latency_s = 600.;
            s.max_age_s = 1800.;
        }
        "wide_no_ps" => s.beta = 0.,
        "wide_future" => s.future = true,
        _ => return Err("unregistered E4 arm".into()),
    }
    Ok(s)
}
#[derive(Clone, Debug, Serialize)]
struct Choice {
    run: usize,
    edge: usize,
    tick: u64,
    prior_path: Vec<usize>,
    selected: Vec<usize>,
    observation: DecisionObservation,
    decision: Decision,
    quantile: f64,
    bypass_probability: f64,
    same_snapshot_uncorrected_probability: f64,
    suffix_delivered_links: usize,
}
struct Policy {
    s: Settings,
    model: Routing,
    rs: RouteState,
    info: Information,
    is: InfoState,
    pending: BTreeMap<(u64, usize), LinkPassage>,
    choices: Vec<Choice>,
    car_passages: usize,
    same_stamp_collisions: usize,
}
impl Policy {
    fn new(x: &Input, turns: &BTreeSet<(usize, usize)>, s: Settings) -> Result<Self> {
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
        let tt = turns
            .iter()
            .map(|&(a, b)| (x.edges[a].id.clone(), x.edges[b].id.clone()))
            .collect();
        let model = core(Routing::new(links, tt, ID, 2, 2000, 2000, 2000, 16))?;
        let priors = x
            .edges
            .iter()
            .map(|e| Prior {
                key: key(&e.id),
                seconds: e.length_m as f64 / 10.,
                version: format!("{}:declared-free", model.graph_id),
                measure: MEASURE.into(),
            })
            .collect::<Vec<_>>();
        let channel = Channel {
            id: "tail-report".into(),
            kind: "direct".into(),
            coverage: priors.iter().map(|p| p.key.clone()).collect(),
            radius_m: s.radius_m,
            latency_s: s.latency_s,
            propagation_mps: s.propagation_mps,
            max_age_s: s.max_age_s,
        };
        let info = core(Information::new(priors, vec![channel], 10000))?;
        let rs = model.initial();
        let is = info.initial();
        Ok(Self {
            s,
            model,
            rs,
            info,
            is,
            pending: BTreeMap::new(),
            choices: vec![],
            car_passages: 0,
            same_stamp_collisions: 0,
        })
    }
}
impl PassagePolicy for Policy {
    fn observe(&mut self, x: &Input, p: &LinkPassage) -> Result<()> {
        need(p.exited > p.entered, "nonpositive passage")?;
        if x.trips[p.run].class == Class::Car {
            self.car_passages += 1;
            match self.pending.entry((p.exited, p.edge)) {
                std::collections::btree_map::Entry::Vacant(e) => {
                    e.insert(p.clone());
                }
                std::collections::btree_map::Entry::Occupied(mut e) => {
                    self.same_stamp_collisions += 1;
                    if p.run < e.get().run {
                        e.insert(p.clone());
                    }
                }
            }
        }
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
        let r = &x.trips[run];
        let hub = x.edges[edge].to;
        if !self.s.active
            || r.class != Class::Car
            || edge >= 32
            || edge % 2 != 0
            || current.len() != 3
            || current[0] != edge
            || hub < 16
            || r.from / 8 == r.to / 8
        {
            return Ok(None);
        }
        let reports = std::mem::take(&mut self.pending)
            .into_values()
            .map(|p| Report {
                channel: "tail-report".into(),
                observation: Observation {
                    key: key(&x.edges[p.edge].id),
                    seconds: (p.exited - p.entered) as f64 / HZ as f64,
                    stamp_s: p.exited as f64 / HZ as f64,
                    start_s: p.entered as f64 / HZ as f64,
                    end_s: p.exited as f64 / HZ as f64,
                    mass_veh: 1.,
                    sensor_xy: xy(x.edges[p.edge].to),
                    source: "completed_E4_car_tail".into(),
                    version: self.model.graph_id.clone(),
                    population: x.trips[p.run].id.clone(),
                    measure: MEASURE.into(),
                },
            })
            .collect::<Vec<_>>();
        let now = tick as f64 / HZ as f64;
        self.is = core(self.info.advance(&self.is, now, &reports))?;
        let obs = core(self.info.observe(&self.is, xy(hub), "en_route"))?;
        let cur = Commitment {
            graph_id: self.model.graph_id.clone(),
            links: current.iter().map(|&e| x.edges[e].id.clone()).collect(),
            position: 0,
        };
        let b = Boundary {
            time_s: now,
            node: x.stops[hub].clone(),
            incoming: Some(x.edges[edge].id.clone()),
        };
        let pref = Preference {
            class: "car".into(),
            purpose: "activity".into(),
            time_weight: 1.,
            distance_s_per_m: 0.,
            money_s_per_unit: 0.,
            logit_scale_s: self.s.theta_s,
            path_size_beta: self.s.beta,
        };
        let (rs, decision) =
            core(
                self.model
                    .decide(&self.rs, &obs, &b, &pref, &x.stops[r.to], Some(&cur), &[]),
            )?;
        self.rs = rs;
        need(
            decision.alternatives.len() == 2,
            "expected two legal overlapping suffixes",
        )?;
        let main_id = &x.edges[32 + hub - 16].id;
        let by_id = &x.edges[34 + hub - 16].id;
        let main = decision
            .alternatives
            .iter()
            .find(|a| a.suffix.first() == Some(main_id))
            .ok_or("main alternative")?;
        let by = decision
            .alternatives
            .iter()
            .find(|a| a.suffix.first() == Some(by_id))
            .ok_or("bypass alternative")?;
        need(
            main.suffix.len() == 2
                && by.suffix.len() == 2
                && main.suffix[1] == by.suffix[1]
                && main.path_size == 7. / 8.
                && by.path_size == 9. / 10.,
            "overlap witness",
        )?;
        let p = by.probability;
        let p0 =
            1. / (1. + ((by.generalized_cost_s - main.generalized_cost_s) / self.s.theta_s).exp());
        let u = quantile(run);
        let chosen = if choose_bypass(u, p) { by } else { main };
        let selected = chosen
            .commitment
            .links
            .iter()
            .map(|id| {
                x.edges
                    .iter()
                    .position(|e| &e.id == id)
                    .ok_or("commitment edge".into())
            })
            .collect::<Result<Vec<_>>>()?;
        let relevant = [&main.suffix[0], &by.suffix[0], &main.suffix[1]];
        let delivered = obs
            .costs
            .iter()
            .filter(|o| o.is_delivered() && relevant.contains(&&o.key.id))
            .count();
        self.choices.push(Choice {
            run,
            edge,
            tick,
            prior_path: current.to_vec(),
            selected: selected.clone(),
            observation: obs,
            decision,
            quantile: u,
            bypass_probability: p,
            same_snapshot_uncorrected_probability: p0,
            suffix_delivered_links: delivered,
        });
        Ok(Some(selected))
    }
}
pub fn run(raw: &[u8], arm: &str) -> Result<Value> {
    let s = settings(arm)?;
    let plan = e4_context(raw)?;
    let mut x = plan.road.clone();
    if s.future {
        x.incidents.retain(|i| i.from < CUTOFF);
    }
    need(
        x.edges.len() == 36
            && x.stops.len() == 18
            && x.absolute_start == 0
            && x.horizon == 86400 * HZ,
        "E3 context",
    )?;
    let mut turns = BTreeSet::new();
    for (i, e) in x.edges.iter().enumerate() {
        for (j, f) in x.edges.iter().enumerate() {
            if e.to == f.from {
                turns.insert((i, j));
            }
        }
    }
    let mut policy = Policy::new(&x, &turns, s)?;
    let (y, audit) = road::execute_routed_indexed(&x, &turns, &mut policy)?;
    let m = e4_observables(&plan, &y.physical)?;
    need(
        y.input.people == y.final_input.people
            && y.input.cargo == y.final_input.cargo
            && y.input.vehicle_ids == y.final_input.vehicle_ids,
        "manifest mutation",
    )?;
    for (a, b) in y.input.trips.iter().zip(&y.final_input.trips) {
        let mut c = a.clone();
        c.path = b.path.clone();
        need(c == *b, "nonroute trip mutation")?;
        if a.class != Class::Car {
            need(a == b, "noncar route mutation")?;
        }
    }
    Ok(
        json!({"schema":ID,"arm":arm,"settings":s,"source_sha256":format!("{:x}",Sha256::digest(raw)),"initial_input_sha256":sha(&x)?,
 "input":y.input,"final_input":y.final_input,"physical":y.physical,"work":y.work,"audit":audit,"passages":y.passages,"changes":y.changes,
 "unfinished_tail_entries":y.unfinished_tail_entries,"quiescent":y.quiescent,"choices":policy.choices,"car_passages":policy.car_passages,"same_stamp_collisions":policy.same_stamp_collisions,
 "graph_id":policy.model.graph_id,"observables":m,"release_accepted":false}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn canonical_quantile_uses_bypass_probability() {
        assert!(choose_bypass(0.25, 0.5));
        assert!(!choose_bypass(0.5, 0.5));
        assert!(!choose_bypass(0., 0.));
        assert!(choose_bypass(0.999, 1.));
    }
    #[test]
    fn stable_report_clock_and_quantile() {
        assert_eq!(xy(16), [0., 0.]);
        assert_eq!(xy(17), [300., 0.]);
        assert_eq!(xy(2), [0., 100.]);
        assert!(quantile(0) > 0. && quantile(0) < 1.);
        assert_eq!(quantile(123), quantile(123 + 65536));
        assert_eq!(settings("stale").unwrap().latency_s, 600.);
    }
}
