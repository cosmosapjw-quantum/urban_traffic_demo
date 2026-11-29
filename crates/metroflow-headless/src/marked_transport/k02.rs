//! K02 conditional clocks for the existing G05/G08 physical supply kernel.
use super::*;
use crate::akm3::coupled::{self, Check, Field, BETA, ROAD_PARAMS};
use serde_json::{json, Value};
use std::collections::BTreeSet;
pub const U: [u64; 4] = [5, 7, 13, 15];
pub const ELL: [u64; 4] = [5, 8, 8, 5];
pub fn group(m: Mark) -> Result<usize> {
    match (m.class, m.speed) {
        (0, 5) => Ok(0),
        (1, 7) => Ok(1),
        (1, 13) => Ok(2),
        (0, 15) => Ok(3),
        _ => Err("unregistered K02 mark".into()),
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Law {
    P1Pre,
    P1Post,
    Conditional,
    Annealed,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Promotion {
    Scan,
    Indexed,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    pub tick: u64,
    pub counts: [u64; 4],
    pub occupied: u64,
    pub pre: Field,
    pub post: Field,
    pub before: [u64; 4],
    pub after: [u64; 4],
    pub nu: f64,
}
/// Per-cell event journal records admissions (Some due) and actual takes (None).
pub type Event = (u64, Mark, u64, Option<u64>);
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct GroupReceipt {
    pub law: Law,
    pub counts: [u64; 4],
    pub field: Field,
    pub clocks: [u64; 4],
    pub renewals: u64,
    pub max_projection_mps: f64,
    pub checks: Check,
    pub updates: u64,
    pub events: Vec<Event>,
    pub samples: Vec<Snapshot>,
    pub max_index_rows: usize,
    pub promotion_visits: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GroupClock {
    pub law: Law,
    pub mode: Promotion,
    pub counts: [u64; 4],
    old: [u64; 4],
    pub clocks: [u64; 4],
    pub field: Field,
    counts_matrix: [[u64; 4]; 4],
    index: [BTreeSet<(u64, Mark)>; 4],
    pub renewals: u64,
    pub max_projection_mps: f64,
    pub checks: Check,
    pub updates: u64,
    events: Vec<Event>,
    samples: Vec<Snapshot>,
    max_index_rows: usize,
    pub promotion_visits: u64,
}
impl GroupClock {
    pub(super) fn new(law: Law, mode: Promotion) -> Self {
        Self {
            law,
            mode,
            counts: [0; 4],
            old: [0; 4],
            clocks: [0; 4],
            field: Field {
                h: vec![0.; 4],
                v: vec![0.; 4],
                p: 1.,
            },
            counts_matrix: [[0; 4]; 4],
            index: std::array::from_fn(|_| BTreeSet::new()),
            renewals: 0,
            max_projection_mps: 0.,
            checks: Check {
                min_slack: 0.,
                gap_error: 0.,
                min_p: 1.,
                max_nu: 0.,
            },
            updates: 0,
            events: vec![],
            samples: vec![],
            max_index_rows: 0,
            promotion_visits: 0,
        }
    }
    pub(super) fn added(&mut self, t: u64, m: Mark, n: u64, due: u64) -> Result<()> {
        let i = group(m)?;
        self.counts[i] = self.counts[i]
            .checked_add(n)
            .ok_or("group count overflow")?;
        if self.mode == Promotion::Indexed {
            self.index[i].insert((due, m));
            self.max_index_rows = self
                .max_index_rows
                .max(self.index.iter().map(BTreeSet::len).sum());
        }
        self.events.push((t, m, n, Some(due)));
        Ok(())
    }
    pub(super) fn taken(&mut self, t: u64, m: Mark, n: u64) -> Result<()> {
        let i = group(m)?;
        self.counts[i] = self.counts[i]
            .checked_sub(n)
            .ok_or("group count underflow")?;
        self.events.push((t, m, n, None));
        Ok(())
    }
    pub(super) fn crossed(
        &mut self,
        travel: &BTreeMap<(u64, Mark), u64>,
    ) -> Result<Vec<(u64, Mark)>> {
        let mut keys = vec![];
        if self.mode == Promotion::Scan {
            for &key in travel.keys() {
                self.promotion_visits += 1;
                if key.0 <= self.clocks[group(key.1)?] {
                    keys.push(key);
                }
            }
        } else {
            for i in 0..4 {
                while let Some(&key) = self.index[i].first() {
                    self.promotion_visits += 1;
                    if key.0 > self.clocks[i] {
                        break;
                    }
                    self.index[i].pop_first();
                    keys.push(key);
                }
            }
        }
        // Both modes commit the same canonical travel-key order.
        keys.sort_unstable();
        Ok(keys)
    }
    pub(super) fn check_mass(
        &self,
        travel: &BTreeMap<(u64, Mark), u64>,
        ready: &BTreeMap<(u64, Mark), u64>,
    ) -> Result<()> {
        let mut counts = [0; 4];
        for (&(_, m), &n) in travel.iter().chain(ready) {
            counts[group(m)?] += n;
        }
        if counts != self.counts {
            return Err("group mark ledger mismatch".into());
        }
        if self.mode == Promotion::Indexed {
            if self.index.iter().map(BTreeSet::len).sum::<usize>() != travel.len() {
                return Err("index cardinality".into());
            }
            for &key in travel.keys() {
                if !self.index[group(key.1)?].contains(&key) {
                    return Err("missing travel index".into());
                }
            }
        }
        Ok(())
    }
    pub(super) fn advance(
        &mut self,
        t: u64,
        step: u64,
        occupied: u64,
        cap: u64,
        sample: bool,
        scratch: &mut coupled::Scratch,
    ) -> Result<()> {
        if occupied > cap
            || self
                .counts
                .iter()
                .zip(ELL)
                .map(|(&n, e)| n * e)
                .sum::<u64>()
                != occupied
        {
            return Err("conditional footprint mismatch".into());
        }
        let n = self.counts;
        if n != self.old {
            self.max_projection_mps = self.max_projection_mps.max(coupled::renew(
                &mut self.field,
                self.old,
                n,
                cap - occupied,
            )?);
            self.old = n;
            self.counts_matrix = coupled::overlaps(n);
            self.renewals += 1;
        }
        let pre = sample.then(|| self.field.clone());
        let before = self.clocks;
        let nu = coupled::hazard(&self.field.h, &n, &ROAD_PARAMS, BETA);
        let c = &self.counts_matrix;
        let annealed = self.law == Law::Annealed;
        self.checks.merge(coupled::advance(
            &mut self.field,
            &n,
            &ROAD_PARAMS,
            &|i, v| coupled::block_leader(n, c, annealed, i, v),
            BETA,
            step as f64 / TICKS as f64,
            scratch,
        )?);
        if n.iter().sum::<u64>() > 0 {
            let gap = self
                .field
                .h
                .iter()
                .zip(n)
                .map(|(&x, w)| x * w as f64)
                .sum::<f64>();
            let err = (gap - (cap - occupied) as f64).abs();
            self.checks.gap_error = self.checks.gap_error.max(err);
            if err > 1e-8 * (1. + cap as f64) {
                return Err("source-renewed gap sum".into());
            }
        }
        for i in 0..4 {
            let inc = (scratch.dx[i] / U[i] as f64 * g08::S as f64).round() as u64;
            if inc > step * g08::S / TICKS {
                return Err("group clock exceeds physical cap".into());
            }
            self.clocks[i] = self.clocks[i]
                .checked_add(inc)
                .ok_or("group clock overflow")?;
        }
        if let Some(pre) = pre {
            self.samples.push(Snapshot {
                tick: t,
                counts: n,
                occupied,
                pre,
                post: self.field.clone(),
                before,
                after: self.clocks,
                nu,
            });
        }
        self.updates += 1;
        Ok(())
    }
    pub(super) fn receipt(&self) -> GroupReceipt {
        GroupReceipt {
            law: self.law,
            counts: self.counts,
            field: self.field.clone(),
            clocks: self.clocks,
            renewals: self.renewals,
            max_projection_mps: self.max_projection_mps,
            checks: self.checks,
            updates: self.updates,
            events: self.events.clone(),
            samples: self.samples.clone(),
            max_index_rows: self.max_index_rows,
            promotion_visits: self.promotion_visits,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Case {
    pub name: String,
    pub law: Law,
    pub incident: bool,
    pub promotion: Promotion,
    pub physical: Physical,
    pub work: Work,
    pub clocks: Vec<g08::ClockReceipt>,
}
pub fn run(
    geometry: Geometry,
    incident: bool,
    step: u64,
    law: Law,
    mode: Promotion,
) -> Result<Case> {
    if !matches!(step, 1 | 2 | 4) {
        return Err("unregistered K02 step".into());
    }
    let cfg = Config {
        geometry,
        step_ticks: step,
        segments: 1,
        model: SpeedModel::Exact,
    };
    let mut r = Run::new(cfg, Backend::Direct)?;
    r.incident_enabled = incident;
    r.post_clock = law != Law::P1Pre;
    for c in &mut r.cells {
        c.clock = Some(match law {
            Law::Conditional | Law::Annealed => g08::Clock::new_conditional(law, mode),
            _ => g08::Clock::new(g08::Arm::P1Eta8),
        });
    }
    let (physical, work, clocks) = r.finish_with_clocks()?;
    let name = match (geometry, incident) {
        (Geometry::Pulse, _) => "pulse",
        (Geometry::Merge, true) => "merge_incident",
        (Geometry::Merge, false) => "merge_clear",
    };
    Ok(Case {
        name: name.into(),
        law,
        incident,
        promotion: mode,
        physical,
        work,
        clocks,
    })
}
#[cfg(test)]
mod consumer_tests {
    use super::*;
    #[test]
    fn actual_pulse_uses_group_threshold_and_preserves_old_p1() {
        let a = run(Geometry::Pulse, true, 1, Law::P1Pre, Promotion::Scan).unwrap();
        let b = g08::run(Geometry::Pulse, 1, 1, g08::Arm::P1Eta8).unwrap();
        assert_eq!(a.physical, b.physical);
        assert_eq!(a.clocks, b.clocks);
        let c = run(
            Geometry::Pulse,
            true,
            1,
            Law::Conditional,
            Promotion::Indexed,
        )
        .unwrap();
        assert_eq!(c.physical.released, c.physical.completed);
        assert!(c.clocks[0].conditional.as_ref().unwrap().renewals > 0);
        assert!(c.clocks[0].conditional.as_ref().unwrap().events.len() > 0);
    }
}

use crate::akm3::pair::{self, Arm as PairArm};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Matrix {
    pub schema: String,
    pub status: String,
    pub model_identity: String,
    pub scope: String,
    pub ring: Vec<coupled::RingRun>,
    pub network: Vec<Case>,
    pub original_transport_ticks: u64,
    pub original_v03: String,
    pub release_accepted: bool,
}
pub fn matrix() -> Result<Matrix> {
    let mut ring = vec![];
    let mut network = vec![];
    for s in pair::scenarios() {
        for arm in [PairArm::Ordered, PairArm::Annealed, PairArm::Context] {
            for dt in [0.25, 0.125, 0.0625] {
                ring.push(coupled::ring(&s, arm, dt, BETA)?);
            }
        }
    }
    for (geo, inc) in [
        (Geometry::Pulse, true),
        (Geometry::Merge, true),
        (Geometry::Merge, false),
    ] {
        for law in [Law::P1Pre, Law::P1Post, Law::Conditional, Law::Annealed] {
            for step in [1, 2, 4] {
                network.push(run(geo, inc, step, law, Promotion::Indexed)?);
            }
        }
    }
    Ok(Matrix{schema:"metroflow_akm3_k02_matrix_v0".into(),status:"EXECUTED_FOR_RESEARCH".into(),model_identity:coupled::ID.into(),
        scope:"actual coupled ring and existing G05 supply kernel; authored mass-interval renewal, not physical owner adjacency or velocity continuity".into(),
        ring,network,original_transport_ticks:0,original_v03:"BLOCKED_UNCHANGED".into(),release_accepted:false})
}
fn ring_error(a: &coupled::RingRun, b: &coupled::RingRun) -> Result<[f64; 4]> {
    if a.scenario != b.scenario
        || a.samples.len() != b.samples.len()
        || a.marks.len() != b.marks.len()
    {
        return Err("unmatched ring".into());
    }
    let mut e = [0.; 4];
    let g = a.samples[0].obs.mean_gap;
    let flux = a.marks.len() as f64 / a.graph.ring_length_m * 6.;
    for (x, y) in a.samples.iter().zip(&b.samples) {
        e[0] += (x.obs.gap_variance - y.obs.gap_variance).abs() / g.powi(2);
        e[1] += (x.obs.flow_veh_s - y.obs.flow_veh_s).abs() / flux;
        e[2] += (x.nu - y.nu).abs() / BETA;
    }
    for x in &mut e[..3] {
        *x /= a.samples.len() as f64;
    }
    for (x, y) in a.marks.iter().zip(&b.marks) {
        if x.owner != y.owner || x.atom != y.atom || x.birth_s != y.birth_s || x.route != y.route {
            return Err("unmatched ring marks".into());
        }
        let (Some(t), Some(u)) = (x.arrival_s, y.arrival_s) else {
            return Err("ring censoring; finite comparison unavailable".into());
        };
        e[3] += (t - u).abs() / 32.;
    }
    e[3] /= a.marks.len() as f64;
    Ok(e)
}
fn mean(p: &Physical) -> Option<f64> {
    (p.completed > 0)
        .then(|| p.completed_age_tick_quanta as f64 / p.completed as f64 / TICKS as f64)
}
pub fn summary(m: &Matrix) -> Result<Value> {
    if m.schema != "metroflow_akm3_k02_matrix_v0"
        || m.model_identity != coupled::ID
        || m.ring.len() != 63
        || m.network.len() != 36
        || m.release_accepted
        || m.original_transport_ticks != 0
    {
        return Err("K02 matrix identity".into());
    }
    let mut re = [[0.; 4]; 3];
    let mut rings = vec![];
    for sc in pair::scenarios() {
        let get = |arm, dt| {
            m.ring
                .iter()
                .find(|x| x.scenario == sc.name && x.arm == arm && x.dt == dt)
                .ok_or("missing ring arm")
        };
        let a = get(PairArm::Ordered, 0.0625)?;
        for (i, (arm, dt)) in [
            (PairArm::Ordered, 0.125),
            (PairArm::Annealed, 0.0625),
            (PairArm::Context, 0.0625),
        ]
        .into_iter()
        .enumerate()
        {
            let b = get(arm, dt)?;
            let e = ring_error(a, b)?;
            if sc.heldout {
                for j in 0..4 {
                    re[i][j] += e[j] / 3.;
                }
            }
            rings.push(json!({"scenario":sc.name,"heldout":sc.heldout,"arm":arm,"dt":dt,"groups":b.graph.types.len(),"equitable":b.graph.equitable,
                "errors":e,"initial_p":b.samples[0].field.p,"final_p":b.samples.last().unwrap().field.p,"final_nu":b.samples.last().unwrap().nu,
                "reference_final_p":a.samples.last().unwrap().field.p,"final_flux":b.samples.last().unwrap().obs.flow_veh_s}));
        }
    }
    let ring_gate = [0, 1, 3]
        .into_iter()
        .all(|j| re[1][j] - re[2][j] > re[0][j]);
    let mut rows = vec![];
    let mut comparisons = vec![];
    let mut drained = true;
    let mut distinct = false;
    for name in ["pulse", "merge_incident", "merge_clear"] {
        let get = |law, step| {
            m.network
                .iter()
                .find(|x| x.name == name && x.law == law && x.physical.config.step_ticks == step)
                .ok_or("missing network arm")
        };
        let c = get(Law::Conditional, 1)?;
        let old = get(Law::P1Pre, 1)?;
        let post = get(Law::P1Post, 1)?;
        let ann = get(Law::Annealed, 1)?;
        let adjacent = get(Law::Conditional, 2)?;
        drained &= c.physical.completed == c.physical.released
            && old.physical.completed == old.physical.released;
        let w = marked_w1(&c.physical, &ann.physical);
        let dt = marked_w1(&c.physical, &adjacent.physical);
        distinct |= matches!((w,dt),(Some(x),Some(y)) if x>y);
        comparisons.push(json!({"name":name,"conditional_vs_annealed_marked_w1_s":w,"conditional_adjacent_marked_w1_s":dt,
            "conditional_vs_original_marked_w1_s":marked_w1(&c.physical,&old.physical),"conditional_vs_post_marked_w1_s":marked_w1(&c.physical,&post.physical),
            "original_vs_post_marked_w1_s":marked_w1(&old.physical,&post.physical),"conditional_vs_original_arrival_w1_s":arrival_w1(&c.physical,&old.physical)}));
        for law in [Law::P1Pre, Law::P1Post, Law::Conditional, Law::Annealed] {
            for step in [1, 2, 4] {
                let r = get(law, step)?;
                let p = &r.physical;
                let last = p.samples.last().ok_or("missing final sample")?;
                rows.push(json!({"name":name,"law":law,"step_ticks":step,"released_veh":p.released as f64/Q as f64,"completed_veh":p.completed as f64/Q as f64,
                "pending_veh":last.pending as f64/Q as f64,"resident_veh":last.resident as f64/Q as f64,"drained":p.completed==p.released,"mean_completed_age_s":mean(p),
                "peak_rows":p.peak_rows,"clock_min_p":r.clocks.iter().map(|x|x.conditional.as_ref().map_or(x.min_p,|c|c.checks.min_p)).fold(1f64,f64::min),
                "max_nu":r.clocks.iter().map(|x|x.conditional.as_ref().map_or(x.max_nu_per_s,|c|c.checks.max_nu)).fold(0f64,f64::max),
                "max_projection_mps":r.clocks.iter().filter_map(|x|x.conditional.as_ref()).map(|c|c.max_projection_mps).reduce(f64::max),
                "renewals":r.clocks.iter().filter_map(|x|x.conditional.as_ref()).map(|c|c.renewals).sum::<u64>()}));
            }
        }
    }
    let select = ring_gate && drained && distinct;
    Ok(
        json!({"schema":"metroflow_akm3_k02_summary_v0","status":if select{"DISCRIMINATOR_PASSED_SCOPED"}else{"BOUNDED_P1_FALLBACK"},
        "model_identity":coupled::ID,"scope":m.scope,"ring_runs":63,"network_runs":36,"ring_rows":rings,"network_rows":rows,
        "ring_error_order":["gap_variance/g0^2","flux/(rho*6)","hazard/.8","arrival_mae/32"],
        "ring_aggregates":[{"arm":"OrderedAdjacent","errors":re[0]},{"arm":"Annealed","errors":re[1]},{"arm":"Context","errors":re[2]}],
        "ring_gate":ring_gate,"all_fine_network_drained":drained,"network_discriminator":distinct,"network_comparisons":comparisons,
        "selected":if select{coupled::ID}else{"akm2-p1-conditional-marked-clock-eta8-v0"},
        "candidate_selected":select,"original_transport_ticks":0,"original_v03":"BLOCKED_UNCHANGED","release_accepted":false}),
    )
}
fn physics(r: &Case) -> Result<Value> {
    let mut v = serde_json::to_value(r).map_err(|e| e.to_string())?;
    let o = v.as_object_mut().ok_or("case object")?;
    o.remove("promotion");
    for c in v["clocks"].as_array_mut().ok_or("clocks")? {
        if let Some(q) = c["conditional"].as_object_mut() {
            q.remove("max_index_rows");
            q.remove("promotion_visits");
        }
    }
    Ok(v)
}
pub fn benchmark() -> Result<Value> {
    use sha2::{Digest, Sha256};
    use std::time::Instant;
    let mut rows = vec![];
    let mut expected = None;
    for rep in 0..3 {
        for mode in if rep % 2 == 0 {
            [Promotion::Scan, Promotion::Indexed]
        } else {
            [Promotion::Indexed, Promotion::Scan]
        } {
            let t = Instant::now();
            let r = run(Geometry::Merge, true, 1, Law::Conditional, mode)?;
            let elapsed = t.elapsed().as_secs_f64();
            let bytes = serde_json::to_vec(&physics(&r)?).map_err(|e| e.to_string())?;
            let digest = format!("{:x}", Sha256::digest(&bytes));
            if let Some(w) = &expected {
                if w != &digest {
                    return Err("promotion physics differ".into());
                }
            } else {
                expected = Some(digest.clone());
            }
            let v = r
                .clocks
                .iter()
                .filter_map(|x| x.conditional.as_ref())
                .map(|x| x.promotion_visits)
                .sum::<u64>();
            let max = r
                .clocks
                .iter()
                .filter_map(|x| x.conditional.as_ref())
                .map(|c| c.max_index_rows)
                .max();
            rows.push(json!({"repetition":rep,"promotion":mode,"wall_s":elapsed,"physics_sha256":digest,"promotion_visits":v,
                "max_per_cell_index_rows":max,"completed":r.physical.completed,"released":r.physical.released,"peak_rows":r.physical.peak_rows}));
        }
    }
    Ok(
        json!({"schema":"metroflow_akm3_k02_bench_v0","status":"MATCHED_PHYSICS_BYTES","scope":"same actual merge incident fine conditional law, including event receipt construction; excludes serialization",
        "trials":rows,"physics_sha256":expected,"simd_claim":false,"parallel_claim":false,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}
