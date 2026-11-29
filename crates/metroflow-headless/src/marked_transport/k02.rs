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
