//! G05 research-only exact marked calendar and delayed footprint credits.
use serde::{Deserialize, Serialize};
pub type Result<T> = std::result::Result<T, String>;
pub const Q: u64 = 320;
pub const TICKS: u64 = 16;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Backend {
    Direct,
    Certified,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Work {
    pub calls: u64,
    pub divisions: u64,
    pub probe_divisions: u64,
    pub scan_visits: u64,
    pub partition_moves: u64,
    pub output_rows: u64,
    pub certified_rows: u64,
    pub stop_blocks: u64,
    pub focus_blocks: u64,
    pub fallback_rows: u64,
}
fn delay(num: u64, base: u64, v: u64) -> Result<u64> {
    if num == 0 || base == 0 || v == 0 {
        return Err("invalid positive readiness input".into());
    }
    let den = base
        .checked_mul(v)
        .ok_or("readiness denominator overflow")?;
    Ok(num.div_ceil(den))
}
pub fn schedule(v: &[u64], num: u64, base: u64, mode: Backend, w: &mut Work) -> Result<Vec<u64>> {
    if num == 0 || base == 0 || v.iter().any(|&x| x == 0 || base.checked_mul(x).is_none()) {
        return Err("invalid readiness input".into());
    }
    w.calls += 1;
    let mut out = vec![0; v.len()];
    let indices: Vec<_> = (0..v.len()).collect();
    let mut budget = 8;
    schedule_block(v, &indices, num, base, mode, 0, &mut budget, &mut out, w)?;
    Ok(out)
}
#[cfg(test)]
mod schedule_tests {
    use super::*;
    #[test]
    fn certificate_is_not_mean_speed() {
        let v = vec![5, 15, 5, 15, 5, 15, 5, 15, 5, 15, 5, 15, 5, 15, 5, 15];
        let mut w = Work::default();
        let expected: Vec<_> = v.iter().map(|x| 1600u64.div_ceil(*x)).collect();
        assert_eq!(
            schedule(&v, 1600, 1, Backend::Certified, &mut w).unwrap(),
            expected
        );
        assert!(w.focus_blocks > 0);
    }
}

#[allow(clippy::too_many_arguments)]
fn schedule_block(
    v: &[u64],
    ids: &[usize],
    num: u64,
    base: u64,
    mode: Backend,
    depth: u32,
    budget: &mut u64,
    out: &mut [u64],
    w: &mut Work,
) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    if mode == Backend::Certified && ids.len() > 4 && *budget >= 2 && depth <= 4 {
        let (mut lo, mut hi) = (u64::MAX, 0);
        for &i in ids {
            lo = lo.min(v[i]);
            hi = hi.max(v[i]);
            w.scan_visits += 1;
        }
        let a = delay(num, base, lo)?;
        w.divisions += 1;
        w.probe_divisions += 1;
        *budget -= 1;
        let b = if hi == lo {
            a
        } else {
            w.divisions += 1;
            w.probe_divisions += 1;
            *budget -= 1;
            delay(num, base, hi)?
        };
        if a == b {
            for &i in ids {
                out[i] = a;
            }
            w.output_rows += ids.len() as u64;
            w.certified_rows += ids.len() as u64;
            w.stop_blocks += 1;
            return Ok(());
        }
        if ids.len() >= 16 && depth < 4 && *budget >= 2 {
            let mid = lo + (hi - lo) / 2;
            let (mut left, mut right) = (Vec::new(), Vec::new());
            for &i in ids {
                if v[i] <= mid {
                    left.push(i)
                } else {
                    right.push(i)
                }
                w.partition_moves += 1;
            }
            if left.is_empty() || right.is_empty() {
                return Err("nonshrinking partition".into());
            }
            w.focus_blocks += 1;
            schedule_block(v, &left, num, base, mode, depth + 1, budget, out, w)?;
            return schedule_block(v, &right, num, base, mode, depth + 1, budget, out, w);
        }
    }
    for &i in ids {
        out[i] = delay(num, base, v[i])?;
        w.divisions += 1;
        w.output_rows += 1;
    }
    if mode == Backend::Certified {
        w.fallback_rows += ids.len() as u64;
    }
    Ok(())
}

#[cfg(test)]
mod reserve_tests {
    use super::*;
    #[test]
    fn uniform_certified_and_budget() {
        let v = vec![10; 256];
        let mut w = Work::default();
        assert_eq!(
            schedule(&v, 1600, 1, Backend::Certified, &mut w).unwrap(),
            vec![160; 256]
        );
        assert_eq!(w.divisions, 1);
        assert_eq!(w.certified_rows, 256);
        let v: Vec<_> = (0..256).map(|i| 1 + i % 31).collect();
        let mut a = Work::default();
        let mut b = Work::default();
        assert_eq!(
            schedule(&v, 1600, 1, Backend::Direct, &mut a).unwrap(),
            schedule(&v, 1600, 1, Backend::Certified, &mut b).unwrap()
        );
        assert!(b.divisions <= 256 + 8 && b.probe_divisions <= 8);
        assert_eq!(b.output_rows, 256);
        assert!(schedule(&[0], 1600, 1, Backend::Certified, &mut b).is_err());
    }
}

use std::collections::{BTreeMap, VecDeque};
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark {
    pub birth: u64,
    pub route: u8,
    pub class: u8,
    pub speed: u64,
}
impl Mark {
    fn footprint(self) -> Result<u64> {
        match self.class {
            0 => Ok(5),
            1 => Ok(8),
            _ => Err("unknown class".into()),
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum SpeedModel {
    Exact,
    Bin2,
    Bin4,
    Mean,
}
impl SpeedModel {
    pub fn speed(self, v: u64) -> u64 {
        match self {
            Self::Exact => v,
            Self::Mean => 10,
            Self::Bin2 | Self::Bin4 => {
                let b = if self == Self::Bin2 { 2 } else { 4 };
                let lo = v / b * b;
                (if v - lo > b / 2 { lo + b } else { lo }).max(1)
            }
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
struct Cell {
    length: u64,
    segments: u64,
    cap: u64,
    next: Option<usize>,
    back_delay: u64,
    available: u64,
    occupied: u64,
    inflight: u64,
    mass: u64,
    birth: u128,
    ready: BTreeMap<(u64, Mark), u64>,
    credits: BTreeMap<u64, u64>,
    clock: Option<g08::Clock>,
}
impl Cell {
    fn new(length: u64, segments: u64, step: u64, next: Option<usize>) -> Result<Self> {
        if length == 0
            || !matches!(segments, 1 | 2 | 4)
            || !matches!(step, 1 | 2 | 4 | 8)
            || length * Q % segments != 0
        {
            return Err("invalid cell geometry".into());
        }
        let cap = length * Q / segments;
        Ok(Self {
            length,
            segments,
            cap,
            next,
            back_delay: delay(length * TICKS, segments * step, 5)? * step,
            available: cap,
            occupied: 0,
            inflight: 0,
            mass: 0,
            birth: 0,
            ready: BTreeMap::new(),
            credits: BTreeMap::new(),
            clock: None,
        })
    }
    fn check(&self) -> Result<()> {
        if self.available + self.occupied + self.inflight != self.cap {
            return Err("credit conservation".into());
        }
        Ok(())
    }
    fn full_check(&self) -> Result<()> {
        self.check()?;
        let mut occ = 0;
        let mut mass = 0;
        let mut birth = 0u128;
        for ((_, m), n) in self
            .ready
            .iter()
            .chain(self.clock.iter().flat_map(|c| c.travel.iter()))
        {
            occ += m.footprint()? * n;
            mass += n;
            birth += m.birth as u128 * (*n as u128);
        }
        if let Some(clock) = &self.clock {
            clock.check_groups(&self.ready)?;
        }
        if occ != self.occupied
            || mass != self.mass
            || birth != self.birth
            || self.credits.values().sum::<u64>() != self.inflight
        {
            return Err("cell stored measure mismatch".into());
        }
        Ok(())
    }
    fn mature(&mut self, t: u64) -> Result<()> {
        while let Some((&due, &n)) = self.credits.first_key_value() {
            if due > t {
                break;
            }
            self.credits.pop_first();
            self.inflight -= n;
            self.available += n;
        }
        self.check()
    }
    fn admit(
        &mut self,
        rows: &[(Mark, u64)],
        t: u64,
        step: u64,
        model: SpeedModel,
        backend: Backend,
        w: &mut Work,
    ) -> Result<()> {
        if self.clock.is_some() {
            return g08::admit(self, rows, t, model, w);
        }
        // Private preflight, then commit; preserve every original mark and exact mass.
        let mut footprint = 0u64;
        for &(m, n) in rows {
            if n == 0 || m.birth > t || m.speed == 0 {
                return Err("invalid admitted mark".into());
            }
            footprint = footprint
                .checked_add(m.footprint()?.checked_mul(n).ok_or("footprint overflow")?)
                .ok_or("footprint overflow")?;
        }
        if footprint > self.available {
            return Err("admission exceeds matured credit".into());
        }
        let speeds: Vec<_> = rows.iter().map(|(m, _)| model.speed(m.speed)).collect();
        let times = schedule(
            &speeds,
            self.length * TICKS,
            self.segments * step,
            backend,
            w,
        )?;
        let due: Vec<_> = times
            .iter()
            .map(|&n| {
                n.checked_mul(step)
                    .and_then(|d| t.checked_add(d))
                    .ok_or("due overflow")
            })
            .collect::<std::result::Result<_, _>>()?;
        self.available -= footprint;
        self.occupied += footprint;
        for ((m, n), due) in rows.iter().zip(due) {
            *self.ready.entry((due, *m)).or_default() += n;
            self.mass += n;
            self.birth += m.birth as u128 * (*n as u128);
        }
        self.check()
    }
    fn take(&mut self, t: u64, mut quota: u64, mut credit: u64) -> Result<Vec<(Mark, u64)>> {
        let mut out = Vec::new();
        while quota > 0 {
            let Some((&key, &n)) = self.ready.first_key_value() else {
                break;
            };
            let (due, m) = key;
            if due > t {
                break;
            }
            let ell = m.footprint()?;
            let k = n.min(quota).min(credit / ell);
            if k == 0 {
                break;
            }
            if k == n {
                self.ready.pop_first();
            } else {
                *self.ready.get_mut(&key).ok_or("missing head")? -= k;
            }
            let used = k * ell;
            quota -= k;
            credit -= used;
            self.occupied -= used;
            self.inflight += used;
            self.mass -= k;
            self.birth -= m.birth as u128 * k as u128;
            if let Some(clock) = &mut self.clock {
                clock.record_take(t, m, k)?;
            }
            *self.credits.entry(t + self.back_delay).or_default() += used;
            out.push((m, k));
        }
        self.check()?;
        Ok(out)
    }
}
#[cfg(test)]
mod credit_tests {
    use super::*;
    #[test]
    fn exact_marked_credit_delay() {
        let mut x = Cell::new(100, 1, 1, None).unwrap();
        let m = Mark {
            birth: 0,
            route: 0,
            class: 0,
            speed: 10,
        };
        let mut w = Work::default();
        x.admit(
            &[(m, 6400)],
            0,
            1,
            SpeedModel::Exact,
            Backend::Certified,
            &mut w,
        )
        .unwrap();
        assert_eq!(x.available, 0);
        assert!(x.take(159, 6400, u64::MAX).unwrap().is_empty());
        assert_eq!(x.take(160, 6400, u64::MAX).unwrap(), vec![(m, 6400)]);
        assert_eq!(x.available, 0);
        x.mature(479).unwrap();
        assert_eq!(x.available, 0);
        x.mature(480).unwrap();
        assert_eq!(x.available, x.cap);
        x.full_check().unwrap();
    }
    #[test]
    fn d13_fast_birth_mark_changes_exit() {
        let mut a = Cell::new(100, 1, 1, None).unwrap();
        let mut b = a.clone();
        let mut w = Work::default();
        let m = |birth, speed| Mark {
            birth,
            route: 0,
            class: 0,
            speed,
        };
        a.admit(
            &[(m(0, 5), 160), (m(128, 15), 160)],
            128,
            1,
            SpeedModel::Exact,
            Backend::Direct,
            &mut w,
        )
        .unwrap();
        b.admit(
            &[(m(128, 5), 160), (m(0, 15), 160)],
            128,
            1,
            SpeedModel::Exact,
            Backend::Direct,
            &mut w,
        )
        .unwrap();
        let x = a.take(288, 320, u64::MAX).unwrap();
        let y = b.take(288, 320, u64::MAX).unwrap();
        assert_eq!(x, vec![(m(128, 15), 160)]);
        assert_eq!(y, vec![(m(0, 15), 160)]);
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Geometry {
    Pulse,
    Merge,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    pub geometry: Geometry,
    pub step_ticks: u64,
    pub segments: u64,
    pub model: SpeedModel,
}
impl Config {
    fn valid(self) -> bool {
        matches!(self.step_ticks, 1 | 2 | 4 | 8) && matches!(self.segments, 1 | 2 | 4)
    }
    fn horizon(self) -> u64 {
        match self.geometry {
            Geometry::Pulse => 60 * TICKS,
            Geometry::Merge => 900 * TICKS,
        }
    }
    fn sample_stride(self) -> u64 {
        match self.geometry {
            Geometry::Pulse => 5 * TICKS,
            Geometry::Merge => 20 * TICKS,
        }
    }
    fn source_cells(self) -> Vec<usize> {
        match self.geometry {
            Geometry::Pulse => vec![0],
            Geometry::Merge => vec![0, self.segments as usize],
        }
    }
    fn cells(self) -> Result<Vec<Cell>> {
        if !self.valid() {
            return Err("invalid fixture config".into());
        }
        let k = self.segments as usize;
        match self.geometry {
            Geometry::Pulse => (0..k)
                .map(|i| {
                    Cell::new(
                        100,
                        self.segments,
                        self.step_ticks,
                        if i + 1 < k { Some(i + 1) } else { None },
                    )
                })
                .collect(),
            Geometry::Merge => (0..3 * k)
                .map(|i| {
                    let group = i / k;
                    let length = [100, 150, 80][group];
                    let next = if i % k + 1 < k {
                        Some(i + 1)
                    } else if group < 2 {
                        Some(2 * k)
                    } else {
                        None
                    };
                    Cell::new(length, self.segments, self.step_ticks, next)
                })
                .collect(),
        }
    }
    // At physical timestamps t in base ticks; not a continuous-time release interpolation.
    pub fn releases(self, t: u64) -> Vec<(Mark, u64)> {
        let mut rows = Vec::new();
        match self.geometry {
            Geometry::Pulse if t == 0 || t == 3 * TICKS => {
                for speed in [5, 15] {
                    rows.push((
                        Mark {
                            birth: t,
                            route: 0,
                            class: 0,
                            speed,
                        },
                        40,
                    ));
                }
            }
            Geometry::Merge if t % TICKS == 0 && t < 300 * TICKS => {
                for route in [0, 1] {
                    for (class, speed) in [(0, 5), (0, 15), (1, 7), (1, 13)] {
                        rows.push((
                            Mark {
                                birth: t,
                                route,
                                class,
                                speed,
                            },
                            40,
                        ));
                    }
                }
            }
            _ => {}
        }
        rows
    }
    fn nominal_quota(self) -> u64 {
        match self.geometry {
            Geometry::Pulse => 160 * self.step_ticks,
            Geometry::Merge => 24 * self.step_ticks,
        }
    }
    fn sending_quota(self, i: usize, t: u64) -> u64 {
        // Only trunk downstream exit has prescribed incident. Entrance supply changes through credits.
        if self.geometry == Geometry::Merge
            && i + 1 == 3 * self.segments as usize
            && (120 * TICKS..200 * TICKS).contains(&t)
        {
            7 * self.step_ticks
        } else {
            self.nominal_quota()
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Sample {
    pub tick: u64,
    pub released: u64,
    pub completed: u64,
    pub pending: u64,
    pub resident: u64,
    pub released_birth: u128,
    pub completed_birth: u128,
    pub pending_birth: u128,
    pub resident_birth: u128,
    pub credits: Vec<[u64; 3]>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Completion {
    pub tick: u64,
    pub mark: Mark,
    pub mass: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Residual {
    pub cell: Option<usize>,
    pub due: Option<u64>,
    pub mark: Mark,
    pub mass: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Physical {
    pub config: Config,
    pub horizon_ticks: u64,
    pub samples: Vec<Sample>,
    pub completions: Vec<Completion>,
    pub remaining: Vec<Residual>,
    pub inflight_credit: Vec<(usize, u64, u64)>,
    pub released: u64,
    pub completed: u64,
    pub completed_age_tick_quanta: u128,
    pub released_birth_tick_quanta: u128,
    pub completed_birth_tick_quanta: u128,
    pub peak_rows: usize,
    pub max_occupied: Vec<u64>,
    pub checked_ticks: u64,
}
#[cfg(test)]
mod fixture_tests {
    use super::*;
    #[test]
    fn source_identity_and_class_geometry() {
        for step in [1, 2, 4, 8] {
            for k in [1, 2, 4] {
                let c = Config {
                    geometry: Geometry::Merge,
                    step_ticks: step,
                    segments: k,
                    model: SpeedModel::Exact,
                };
                assert_eq!(
                    c.cells().unwrap().iter().map(|x| x.cap).sum::<u64>(),
                    330 * Q
                );
                let m = (0..c.horizon())
                    .step_by(step as usize)
                    .flat_map(|t| c.releases(t))
                    .map(|(_, n)| n)
                    .sum::<u64>();
                assert_eq!(m, 300 * Q);
                assert_eq!(c.sending_quota(3 * k as usize - 1, 120 * TICKS), 7 * step);
                assert_eq!(c.sending_quota(0, 120 * TICKS), 24 * step);
            }
        }
    }
}

struct Run {
    cfg: Config,
    backend: Backend,
    work: Work,
    cells: Vec<Cell>,
    pending: Vec<VecDeque<(Mark, u64)>>,
    pending_mass: u64,
    pending_birth: u128,
    released: BTreeMap<Mark, u64>,
    released_mass: u64,
    released_birth: u128,
    completed: BTreeMap<(u64, Mark), u64>,
    completed_mass: u64,
    completed_birth: u128,
    completed_age: u128,
    samples: Vec<Sample>,
    peak_rows: usize,
    max_occupied: Vec<u64>,
    checked_ticks: u64,
    incident_enabled: bool,
    post_clock: bool,
    gate: Option<Vec<k03::GateCell>>,
}
impl Run {
    fn new(cfg: Config, backend: Backend) -> Result<Self> {
        let cells = cfg.cells()?;
        let max_occupied = vec![0; cells.len()];
        let pending = cfg.source_cells().iter().map(|_| VecDeque::new()).collect();
        Ok(Self {
            cfg,
            backend,
            work: Work::default(),
            cells,
            pending,
            pending_mass: 0,
            pending_birth: 0,
            released: BTreeMap::new(),
            released_mass: 0,
            released_birth: 0,
            completed: BTreeMap::new(),
            completed_mass: 0,
            completed_birth: 0,
            completed_age: 0,
            samples: Vec::new(),
            peak_rows: 0,
            max_occupied,
            checked_ticks: 0,
            incident_enabled: true,
            post_clock: false,
            gate: None,
        })
    }
    fn release(&mut self, t: u64) {
        for (m, n) in self.cfg.releases(t) {
            *self.released.entry(m).or_default() += n;
            self.released_mass += n;
            self.released_birth += m.birth as u128 * n as u128;
            self.pending[m.route as usize].push_back((m, n));
            self.pending_mass += n;
            self.pending_birth += m.birth as u128 * n as u128;
        }
    }
    fn sample(&self, t: u64) -> Sample {
        Sample {
            tick: t,
            released: self.released_mass,
            completed: self.completed_mass,
            pending: self.pending_mass,
            resident: self.cells.iter().map(|x| x.mass).sum(),
            released_birth: self.released_birth,
            completed_birth: self.completed_birth,
            pending_birth: self.pending_birth,
            resident_birth: self.cells.iter().map(|x| x.birth).sum(),
            credits: self
                .cells
                .iter()
                .map(|x| [x.available, x.occupied, x.inflight])
                .collect(),
        }
    }
    fn check(&mut self, t: u64) -> Result<()> {
        let x = self.sample(t);
        if x.released != x.completed + x.pending + x.resident
            || x.released_birth != x.completed_birth + x.pending_birth + x.resident_birth
        {
            return Err("global integer mark ledger mismatch".into());
        }
        for (i, c) in self.cells.iter().enumerate() {
            c.check()?;
            self.max_occupied[i] = self.max_occupied[i].max(c.occupied);
        }
        self.peak_rows = self.peak_rows.max(
            self.pending.iter().map(VecDeque::len).sum::<usize>()
                + self
                    .cells
                    .iter()
                    .map(|c| {
                        c.ready.len()
                            + c.credits.len()
                            + c.clock.as_ref().map_or(0, |x| x.travel.len())
                    })
                    .sum::<usize>(),
        );
        self.checked_ticks += 1;
        if t % self.cfg.sample_stride() == 0 {
            for c in &self.cells {
                c.full_check()?;
            }
            self.samples.push(x);
        }
        Ok(())
    }
    fn receive(&mut self, i: usize, rows: &[(Mark, u64)], t: u64) -> Result<()> {
        if rows.is_empty() {
            return Ok(());
        }
        if let Some(gates) = &mut self.gate {
            return gates[i].admit(&mut self.cells[i], rows, t, self.cfg.step_ticks);
        }
        self.cells[i].admit(
            rows,
            t,
            self.cfg.step_ticks,
            self.cfg.model,
            self.backend,
            &mut self.work,
        )
    }
    fn step(&mut self, t: u64) -> Result<()> {
        let pre = self
            .cells
            .first()
            .is_some_and(|c| c.clock.is_some())
            .then(|| self.cells.iter().map(|c| c.occupied).collect::<Vec<_>>());
        for c in &mut self.cells {
            c.mature(t)?;
            g08::promote(c, t)?;
        }
        self.release(t);
        let mut recv = vec![self.cfg.nominal_quota(); self.cells.len()];
        // Each receiver has one total admission quota for this tick. Released credit
        // travels backward; no immediate reuse of departure space.
        for i in (0..self.cells.len()).rev() {
            let q = if self.incident_enabled {
                self.cfg.sending_quota(i, t)
            } else {
                self.cfg.nominal_quota()
            };
            if let Some(j) = self.cells[i].next {
                let offer = q.min(recv[j]);
                let credit = self.cells[j].available;
                let rows = self.cells[i].take(t, offer, credit)?;
                if let Some(gates) = &mut self.gate {
                    gates[i].record_take(t, &rows);
                }
                let n = rows.iter().map(|x| x.1).sum::<u64>();
                if n > offer {
                    return Err("shared receiver quota exceeded".into());
                }
                recv[j] -= n;
                self.receive(j, &rows, t)?;
            } else {
                let rows = self.cells[i].take(t, q, u64::MAX)?;
                if let Some(gates) = &mut self.gate {
                    gates[i].record_take(t, &rows);
                }
                for (m, n) in rows {
                    *self.completed.entry((t, m)).or_default() += n;
                    self.completed_mass += n;
                    self.completed_birth += m.birth as u128 * n as u128;
                    self.completed_age += (t - m.birth) as u128 * n as u128;
                }
            }
        }
        for (r, i) in self.cfg.source_cells().into_iter().enumerate() {
            let mut quota = recv[i];
            let mut credit = self.cells[i].available;
            let mut rows = Vec::new();
            while quota > 0 {
                let Some(&(m, n)) = self.pending[r].front() else {
                    break;
                };
                let ell = m.footprint()?;
                let k = n.min(quota).min(credit / ell);
                if k == 0 {
                    break;
                }
                if k == n {
                    self.pending[r].pop_front();
                } else {
                    self.pending[r].front_mut().unwrap().1 -= k;
                }
                quota -= k;
                credit -= ell * k;
                self.pending_mass -= k;
                self.pending_birth -= m.birth as u128 * k as u128;
                rows.push((m, k));
            }
            self.receive(i, &rows, t)?;
        }
        self.check(t)?;
        if let Some(pre) = pre {
            for (c, occ) in self.cells.iter_mut().zip(pre) {
                g08::advance_cell(
                    c,
                    t,
                    self.cfg.step_ticks,
                    if self.post_clock { c.occupied } else { occ },
                    t % self.cfg.sample_stride() == 0,
                )?;
            }
        }
        Ok(())
    }
    fn finish(self) -> Result<(Physical, Work)> {
        let (p, w, _) = self.finish_with_clocks()?;
        Ok((p, w))
    }
    fn finish_with_clocks(mut self) -> Result<(Physical, Work, Vec<g08::ClockReceipt>)> {
        let horizon = self.cfg.horizon();
        for t in (0..horizon).step_by(self.cfg.step_ticks as usize) {
            self.step(t)?;
        }
        self.finish_after_steps()
    }
    fn finish_after_steps(mut self) -> Result<(Physical, Work, Vec<g08::ClockReceipt>)> {
        let horizon = self.cfg.horizon();
        for c in &self.cells {
            c.full_check()?;
        }
        self.samples.push(self.sample(horizon));
        let mut actual = BTreeMap::<Mark, u64>::new();
        let mut remaining = Vec::new();
        let mut inflight_credit = Vec::new();
        for q in &self.pending {
            for &(m, n) in q {
                *actual.entry(m).or_default() += n;
                remaining.push(Residual {
                    cell: None,
                    due: None,
                    mark: m,
                    mass: n,
                });
            }
        }
        for (i, c) in self.cells.iter().enumerate() {
            for (&(due, m), &n) in &c.ready {
                *actual.entry(m).or_default() += n;
                remaining.push(Residual {
                    cell: Some(i),
                    due: Some(due),
                    mark: m,
                    mass: n,
                });
            }
            if let Some(clock) = &c.clock {
                for (&(_, m), &n) in &clock.travel {
                    *actual.entry(m).or_default() += n;
                    remaining.push(Residual {
                        cell: Some(i),
                        due: None,
                        mark: m,
                        mass: n,
                    });
                }
            }
            for (&due, &n) in &c.credits {
                inflight_credit.push((i, due, n));
            }
        }
        let mut completions = Vec::new();
        for ((tick, m), n) in self.completed {
            *actual.entry(m).or_default() += n;
            completions.push(Completion {
                tick,
                mark: m,
                mass: n,
            });
        }
        if actual != self.released {
            return Err("per-mark final conservation".into());
        }
        Ok((
            Physical {
                config: self.cfg,
                horizon_ticks: horizon,
                samples: self.samples,
                completions,
                remaining,
                inflight_credit,
                released: self.released_mass,
                completed: self.completed_mass,
                completed_age_tick_quanta: self.completed_age,
                released_birth_tick_quanta: self.released_birth,
                completed_birth_tick_quanta: self.completed_birth,
                peak_rows: self.peak_rows,
                max_occupied: self.max_occupied,
                checked_ticks: self.checked_ticks,
            },
            self.work,
            self.cells
                .iter()
                .filter_map(|c| c.clock.as_ref().map(|x| x.receipt()))
                .collect(),
        ))
    }
}
pub fn simulate(cfg: Config, backend: Backend) -> Result<(Physical, Work)> {
    Run::new(cfg, backend)?.finish()
}
/// Completion-measure W1 in seconds, only for drained identical total source mass.
pub fn arrival_w1(a: &Physical, b: &Physical) -> Option<f64> {
    if a.released == 0
        || a.released != b.released
        || a.completed != a.released
        || b.completed != b.released
    {
        return None;
    }
    let mut delta = BTreeMap::<u64, i128>::new();
    for x in &a.completions {
        *delta.entry(x.tick).or_default() += x.mass as i128;
    }
    for x in &b.completions {
        *delta.entry(x.tick).or_default() -= x.mass as i128;
    }
    let (mut prev, mut c, mut area) = (0u64, 0i128, 0u128);
    for (t, d) in delta {
        area += (t - prev) as u128 * c.unsigned_abs();
        c += d;
        prev = t;
    }
    if c != 0 {
        return None;
    }
    Some(area as f64 / (a.released as f64 * TICKS as f64))
}

/// Mark-conditioned arrival W1, averaged over matched original mark masses.
/// Unlike marginal W1, this couples only within each birth/route/class/speed mark.
pub fn marked_w1(a: &Physical, b: &Physical) -> Option<f64> {
    if a.released == 0
        || a.released != b.released
        || a.completed != a.released
        || b.completed != b.released
    {
        return None;
    }
    let mut delta = BTreeMap::<Mark, BTreeMap<u64, i128>>::new();
    for x in &a.completions {
        *delta.entry(x.mark).or_default().entry(x.tick).or_default() += x.mass as i128;
    }
    for x in &b.completions {
        *delta.entry(x.mark).or_default().entry(x.tick).or_default() -= x.mass as i128;
    }
    let mut area = 0u128;
    for (_, d) in delta {
        let (mut prev, mut c) = (0u64, 0i128);
        for (t, n) in d {
            area += (t - prev) as u128 * c.unsigned_abs();
            c += n;
            prev = t;
        }
        if c != 0 {
            return None;
        }
    }
    Some(area as f64 / (a.released as f64 * TICKS as f64))
}
#[cfg(test)]
mod science_tests {
    use super::*;
    use crate::kinetics::Kinetics;
    #[test]
    fn pulse_actual_first_passage_and_backend_identity() {
        let kin = Kinetics {
            preferred_mps: 15.,
            response_s: 2.,
            accel_mps2: 2.,
            brake_mps2: 4.,
            entry_mps: 0.,
        };
        let expected =
            (kin.passage(5., 5., 100.).unwrap().0 + kin.passage(15., 15., 100.).unwrap().0) / 2.;
        assert!((expected - 40. / 3.).abs() < 1e-12);
        for j in [1, 2, 4, 8] {
            for k in [1, 2, 4] {
                let cfg = Config {
                    geometry: Geometry::Pulse,
                    step_ticks: j,
                    segments: k,
                    model: SpeedModel::Exact,
                };
                let (a, _) = simulate(cfg, Backend::Direct).unwrap();
                let (b, _) = simulate(cfg, Backend::Certified).unwrap();
                assert_eq!(a, b);
                assert_eq!(a.completed, a.released);
                let mean = a.completed_age_tick_quanta as f64 / (a.completed * TICKS) as f64;
                assert!(
                    mean >= expected - 1e-12
                        && mean < expected + (k * j) as f64 / TICKS as f64 + 1e-12
                );
                for x in &a.completions {
                    assert_eq!(
                        x.tick - x.mark.birth,
                        delay(100 * TICKS, k * j, x.mark.speed).unwrap() * k * j
                    );
                }
                let mean_cfg = Config {
                    model: SpeedModel::Mean,
                    ..cfg
                };
                let (m, _) = simulate(mean_cfg, Backend::Direct).unwrap();
                assert!(marked_w1(&a, &m).unwrap() >= arrival_w1(&a, &m).unwrap() - 1e-12);
            }
        }
    }
    #[test]
    fn real_merge_exact_conservation_and_backend_identity() {
        let cfg = Config {
            geometry: Geometry::Merge,
            step_ticks: 4,
            segments: 2,
            model: SpeedModel::Exact,
        };
        let (a, _) = simulate(cfg, Backend::Direct).unwrap();
        let (b, _) = simulate(cfg, Backend::Certified).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.released, 300 * Q);
        assert_eq!(a.checked_ticks, 3600);
        assert_eq!(
            a.samples.last().unwrap().released,
            a.samples.last().unwrap().pending + a.samples.last().unwrap().resident + a.completed
        );
        assert!(a
            .max_occupied
            .iter()
            .zip(cfg.cells().unwrap())
            .all(|(&n, c)| n <= c.cap));
        if a.completed != a.released {
            assert!(arrival_w1(&a, &b).is_none());
        } else {
            assert_eq!(marked_w1(&a, &b), Some(0.));
        }
    }
    #[test]
    fn class_footprint_not_vehicle_count() {
        let mut c = Cell::new(100, 1, 1, None).unwrap();
        let mut w = Work::default();
        let m = Mark {
            birth: 0,
            route: 0,
            class: 1,
            speed: 10,
        };
        c.admit(
            &[(m, 4000)],
            0,
            1,
            SpeedModel::Exact,
            Backend::Direct,
            &mut w,
        )
        .unwrap();
        assert_eq!(c.available, 0);
        assert_eq!(c.occupied, 100 * Q);
        assert!(c
            .admit(&[(m, 1)], 0, 1, SpeedModel::Exact, Backend::Direct, &mut w)
            .is_err());
        assert_eq!(c.mass, 4000);
        c.full_check().unwrap();
    }
}

pub mod g08;
pub mod k02;
pub mod k03;

pub mod g09;

pub mod k04;
