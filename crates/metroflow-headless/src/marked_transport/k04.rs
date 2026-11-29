//! K04: aligned homogeneous footprint-rank supply, distinct from P1 kinetics.
use super::{Config, Geometry, Mark, Result, SpeedModel};
use crate::akm3::finite_volume::{
    Delay, HistoryMode, Totals, BASE_TICKS, MASS_PER_VEH, RANK_PER_M,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
pub const ID: &str = "akm3-k04-aligned-footprint-rank-v0";
pub const P1: &str = "akm2-p1-conditional-marked-clock-eta8-v0";

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Case {
    Pulse,
    MergeIncident,
    MergeClear,
    DivergeRed,
    DivergeClear,
}
pub const CASES: [Case; 5] = [
    Case::Pulse,
    Case::MergeIncident,
    Case::MergeClear,
    Case::DivergeRed,
    Case::DivergeClear,
];
impl Case {
    fn lengths(self) -> &'static [u64] {
        if self == Self::Pulse {
            &[100]
        } else {
            &[100, 150, 80]
        }
    }
    fn merge(self) -> bool {
        matches!(self, Self::MergeIncident | Self::MergeClear)
    }
    fn diverge(self) -> bool {
        matches!(self, Self::DivergeRed | Self::DivergeClear)
    }
    fn horizon(self) -> u64 {
        if self == Self::Pulse {
            60 * BASE_TICKS
        } else {
            900 * BASE_TICKS
        }
    }
    fn stride(self) -> u64 {
        if self == Self::Pulse {
            5 * BASE_TICKS
        } else {
            20 * BASE_TICKS
        }
    }
    fn nominal(self, step: u64) -> u64 {
        if self == Self::Pulse {
            19200 * step
        } else {
            2880 * step
        }
    }
    fn restricted(t: u64) -> bool {
        (120 * BASE_TICKS..200 * BASE_TICKS).contains(&t)
    }
    fn source(self, mark: Mark) -> usize {
        if self.merge() {
            mark.route as usize
        } else {
            0
        }
    }
    fn destination(self, i: usize, mark: Mark) -> Option<usize> {
        if self.merge() && i < 2 {
            Some(2)
        } else if self.diverge() && i == 0 {
            Some(1 + mark.route as usize)
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Piece {
    pub mark: Mark,
    pub rank: u64,
}
fn factor(m: Mark) -> Result<u64> {
    Ok(40 / m.footprint()?)
}
fn mass(p: Piece) -> Result<u64> {
    p.rank
        .checked_mul(factor(p.mark)?)
        .ok_or("count overflow".into())
}
fn birth(p: Piece) -> Result<u128> {
    Ok(mass(p)? as u128 * p.mark.birth as u128)
}
fn append(q: &mut VecDeque<Piece>, p: Piece) {
    if let Some(x) = q.back_mut() {
        if x.mark == p.mark {
            x.rank += p.rank;
            return;
        }
    }
    q.push_back(p)
}
fn pop(q: &mut VecDeque<Piece>, r: u64) -> Result<Piece> {
    let h = q.front_mut().ok_or("missing FIFO head")?;
    if r == 0 || r > h.rank {
        return Err("invalid FIFO split".into());
    }
    let p = Piece {
        mark: h.mark,
        rank: r,
    };
    h.rank -= r;
    if h.rank == 0 {
        q.pop_front();
    }
    Ok(p)
}
struct Cell {
    d: Delay,
    q: VecDeque<Piece>,
    count: u64,
    birth: u128,
}
impl Cell {
    fn take(&mut self, r: u64) -> Result<Piece> {
        let p = pop(&mut self.q, r)?;
        self.count = self
            .count
            .checked_sub(mass(p)?)
            .ok_or("cell count underflow")?;
        self.birth = self
            .birth
            .checked_sub(birth(p)?)
            .ok_or("cell birth underflow")?;
        Ok(p)
    }
    fn give(&mut self, p: Piece) -> Result<()> {
        self.count += mass(p)?;
        self.birth += birth(p)?;
        append(&mut self.q, p);
        Ok(())
    }
    fn check(&self) -> Result<()> {
        let mut r = 0;
        let mut c = 0;
        let mut b = 0;
        for &p in &self.q {
            r += p.rank;
            c += mass(p)?;
            b += birth(p)?;
        }
        if (r, c, b) != (self.d.occupied(), self.count, self.birth) {
            return Err("cell rank/count/birth mismatch".into());
        }
        Ok(())
    }
}
fn record(h: &mut Sha256, t: u64, link: usize, side: u64, p: Piece) {
    for x in [
        t,
        link as u64,
        side,
        p.mark.birth,
        p.mark.route as u64,
        p.mark.class as u64,
        p.mark.speed,
        p.rank,
    ] {
        h.update(x.to_le_bytes());
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Completion {
    pub tick: u64,
    pub mark: Mark,
    pub rank: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Residual {
    pub link: Option<usize>,
    pub mark: Mark,
    pub rank: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Snapshot {
    pub tick: u64,
    pub released_rank: u64,
    pub completed_rank: u64,
    pub pending_rank: u64,
    pub resident_rank: u64,
    pub released_count: u64,
    pub completed_count: u64,
    pub pending_count: u64,
    pub resident_count: u64,
    pub released_birth: u128,
    pub completed_birth: u128,
    pub pending_birth: u128,
    pub resident_birth: u128,
    pub boundary: Vec<Totals>,
    pub eligible: Vec<u64>,
    pub vacancy: Vec<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Physical {
    pub snapshots: Vec<Snapshot>,
    pub completions: Vec<Completion>,
    pub residual: Vec<Residual>,
    pub released_rank: u64,
    pub completed_rank: u64,
    pub pending_rank: u64,
    pub resident_rank: u64,
    pub released_count: u64,
    pub completed_count: u64,
    pub pending_count: u64,
    pub resident_count: u64,
    pub completed_age_tick_count: u128,
    pub boundary_sha256: String,
    pub physical_mark_events: u64,
    pub peak_occupied: Vec<u64>,
    pub peak_eligible: Vec<u64>,
    pub min_vacancy: Vec<u64>,
    pub peak_receive_rank: Vec<u64>,
    pub peak_receive_count: Vec<u64>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NetworkRun {
    pub case: Case,
    pub segments: usize,
    pub step_ticks: u64,
    pub history: HistoryMode,
    pub history_slots: usize,
    pub history_bytes: usize,
    pub cell_ticks: u64,
    pub peak_cell_rows: usize,
    pub physical: Physical,
}
#[derive(Default)]
struct Ledger {
    rr: u64,
    rc: u64,
    rb: u128,
    cr: u64,
    cc: u64,
    cb: u128,
    pr: u64,
    pc: u64,
    pb: u128,
    age: u128,
}
fn snap(t: u64, l: &Ledger, cells: &[Cell], whole: &[Delay]) -> Result<Snapshot> {
    let r = cells.iter().map(|x| x.d.occupied()).sum::<u64>();
    let c = cells.iter().map(|x| x.count).sum::<u64>();
    let b = cells.iter().map(|x| x.birth).sum::<u128>();
    if (l.rr, l.rc, l.rb) != (l.cr + l.pr + r, l.cc + l.pc + c, l.cb + l.pb + b) {
        return Err("global rank/count/birth conservation".into());
    }
    Ok(Snapshot {
        tick: t,
        released_rank: l.rr,
        completed_rank: l.cr,
        pending_rank: l.pr,
        resident_rank: r,
        released_count: l.rc,
        completed_count: l.cc,
        pending_count: l.pc,
        resident_count: c,
        released_birth: l.rb,
        completed_birth: l.cb,
        pending_birth: l.pb,
        resident_birth: b,
        boundary: whole.iter().map(|x| x.now).collect(),
        eligible: whole.iter().map(Delay::eligible).collect::<Result<_>>()?,
        vacancy: whole.iter().map(Delay::vacancy).collect::<Result<_>>()?,
    })
}
pub fn run(case: Case, k: usize, step: u64, mode: HistoryMode) -> Result<NetworkRun> {
    let lens = case.lengths();
    let nl = lens.len();
    let n = nl * k;
    let horizon = case.horizon();
    if !matches!(k, 1 | 2 | 4 | 8) || !matches!(step, 1 | 2 | 4) || horizon % step != 0 {
        return Err("unregistered K04 grid".into());
    }
    let steps = (horizon / step) as usize;
    let mut cells = Vec::with_capacity(n);
    let mut whole = Vec::with_capacity(nl);
    for &len in lens {
        whole.push(Delay::new(len, 1, step, steps, mode)?);
        for _ in 0..k {
            cells.push(Cell {
                d: Delay::new(len, k, step, steps, mode)?,
                q: VecDeque::new(),
                count: 0,
                birth: 0,
            });
        }
    }
    let slots = cells.iter().map(|x| x.d.slots()).sum::<usize>()
        + whole.iter().map(Delay::slots).sum::<usize>();
    let mut pending = vec![VecDeque::<Piece>::new(); nl];
    let mut incoming = vec![Vec::<Piece>::new(); n];
    let mut send = vec![0; n];
    let mut recv = vec![0; n];
    let mut enter = vec![0; n];
    let mut leave = vec![0; n];
    let mut sc = vec![0; nl];
    let mut rc = vec![0; nl];
    let nominal = case.nominal(step);
    let mut peak_occ = vec![0; nl];
    let mut peak_queue = vec![0; nl];
    let mut min_vac = lens.iter().map(|x| x * RANK_PER_M).collect::<Vec<_>>();
    let mut peak_recv = vec![0; nl];
    let mut peak_rc = vec![0; nl];
    let mut peak_rows = 0usize;
    let mut l = Ledger::default();
    let mut h = Sha256::new();
    let mut events = 0;
    let mut released = BTreeMap::<Mark, u64>::new();
    let mut completed = BTreeMap::<(u64, Mark), u64>::new();
    let mut snapshots = vec![snap(0, &l, &cells, &whole)?];
    let config = Config {
        geometry: if case == Case::Pulse {
            Geometry::Pulse
        } else {
            Geometry::Merge
        },
        step_ticks: 1,
        segments: 1,
        model: SpeedModel::Exact,
    };
    for s in 0..steps {
        let t = s as u64 * step;
        let end = t + step;
        if t % 2 == 0 {
            for (m, q) in config.releases(t / 2) {
                let p = Piece {
                    mark: m,
                    rank: q * 6 * m.footprint()?,
                };
                l.rr += p.rank;
                l.rc += mass(p)?;
                l.rb += birth(p)?;
                l.pr += p.rank;
                l.pc += mass(p)?;
                l.pb += birth(p)?;
                *released.entry(m).or_default() += p.rank;
                append(&mut pending[case.source(m)], p);
            }
        }
        for i in 0..n {
            (send[i], recv[i]) = cells[i].d.budgets()?;
            enter[i] = 0;
            leave[i] = 0;
            if !incoming[i].is_empty() {
                return Err("staging not empty".into());
            }
        }
        for j in 0..nl {
            if whole[j].budgets()? != (send[(j + 1) * k - 1], recv[j * k]) {
                return Err(format!("partition boundary budgets differ at {t}/{j}/{k}"));
            }
            sc[j] = if case == Case::MergeIncident && j == 2 && Case::restricted(t) {
                840 * step
            } else {
                nominal
            };
            rc[j] = nominal;
        }
        // Only old queues can send; staged arrivals cannot relay this step.
        // Reversed physical link order is the explicit merge priority.
        for i in (0..n).rev() {
            let j = i / k;
            let boundary = i % k == k - 1;
            while send[i] > 0 {
                let Some(head) = cells[i].q.front().copied() else {
                    return Err("eligible rank missing".into());
                };
                let dest = if boundary {
                    case.destination(j, head.mark).map(|x| x * k)
                } else {
                    Some(i + 1)
                };
                if boundary
                    && case == Case::DivergeRed
                    && j == 0
                    && head.mark.route == 1
                    && Case::restricted(t)
                {
                    break;
                }
                let mut r = send[i].min(head.rank);
                if boundary {
                    r = r.min(sc[j] / factor(head.mark)?);
                }
                if let Some(z) = dest {
                    r = r.min(recv[z]);
                    if boundary {
                        r = r.min(rc[z / k] / factor(head.mark)?);
                    }
                }
                if r == 0 {
                    break;
                }
                let p = cells[i].take(r)?;
                let m = mass(p)?;
                send[i] -= r;
                leave[i] += r;
                if boundary {
                    sc[j] -= m;
                    record(&mut h, end, j, 1, p);
                    events += 1;
                }
                if let Some(z) = dest {
                    recv[z] -= r;
                    enter[z] += r;
                    incoming[z].push(p);
                    if boundary {
                        rc[z / k] -= m;
                        record(&mut h, end, z / k, 0, p);
                        events += 1;
                    }
                } else {
                    l.cr += r;
                    l.cc += m;
                    l.cb += birth(p)?;
                    let age = end.checked_sub(2 * p.mark.birth).ok_or("negative age")?;
                    l.age += age as u128 * m as u128;
                    *completed.entry((end, p.mark)).or_default() += r;
                }
            }
        }
        for j in 0..nl {
            let i = j * k;
            while let Some(head) = pending[j].front().copied() {
                let r = head.rank.min(recv[i]).min(rc[j] / factor(head.mark)?);
                if r == 0 {
                    break;
                }
                let p = pop(&mut pending[j], r)?;
                let m = mass(p)?;
                recv[i] -= r;
                rc[j] -= m;
                enter[i] += r;
                incoming[i].push(p);
                l.pr -= r;
                l.pc -= m;
                l.pb -= birth(p)?;
                record(&mut h, end, j, 0, p);
                events += 1;
            }
        }
        for i in 0..n {
            cells[i].d.commit(enter[i], leave[i])?;
            for p in incoming[i].drain(..) {
                cells[i].give(p)?;
            }
        }
        for j in 0..nl {
            whole[j].commit(enter[j * k], leave[(j + 1) * k - 1])?;
            if cells[j * k..(j + 1) * k]
                .iter()
                .map(|x| x.d.occupied())
                .sum::<u64>()
                != whole[j].occupied()
            {
                return Err("physical storage mismatch".into());
            }
            peak_occ[j] = peak_occ[j].max(whole[j].occupied());
            peak_queue[j] = peak_queue[j].max(whole[j].eligible()?);
            min_vac[j] = min_vac[j].min(whole[j].vacancy()?);
            peak_recv[j] = peak_recv[j].max(enter[j * k]);
            peak_rc[j] = peak_rc[j].max(nominal - rc[j]);
        }
        peak_rows = peak_rows.max(cells.iter().map(|x| x.q.len()).sum::<usize>());
        let r = cells.iter().map(|x| x.d.occupied()).sum::<u64>();
        let c = cells.iter().map(|x| x.count).sum::<u64>();
        let b = cells.iter().map(|x| x.birth).sum::<u128>();
        if (l.rr, l.rc, l.rb) != (l.cr + l.pr + r, l.cc + l.pc + c, l.cb + l.pb + b) {
            return Err("per-tick mass/birth ledger".into());
        }
        if end % case.stride() == 0 || end == horizon {
            for c in &cells {
                c.check()?;
            }
            snapshots.push(snap(end, &l, &cells, &whole)?);
        }
    }
    let mut rem = BTreeMap::<(Option<usize>, Mark), u64>::new();
    for q in &pending {
        for p in q {
            *rem.entry((None, p.mark)).or_default() += p.rank;
        }
    }
    for (i, c) in cells.iter().enumerate() {
        c.check()?;
        for p in &c.q {
            *rem.entry((Some(i / k), p.mark)).or_default() += p.rank;
        }
    }
    let mut actual = BTreeMap::<Mark, u64>::new();
    for ((_, m), r) in &rem {
        *actual.entry(*m).or_default() += r;
    }
    for ((_, m), r) in &completed {
        *actual.entry(*m).or_default() += r;
    }
    if actual != released {
        return Err("per-mark rank conservation".into());
    }
    let last = snapshots.last().ok_or("no final sample")?;
    let physical = Physical {
        released_rank: l.rr,
        completed_rank: l.cr,
        pending_rank: l.pr,
        resident_rank: last.resident_rank,
        released_count: l.rc,
        completed_count: l.cc,
        pending_count: l.pc,
        resident_count: last.resident_count,
        completed_age_tick_count: l.age,
        boundary_sha256: format!("{:x}", h.finalize()),
        physical_mark_events: events,
        peak_occupied: peak_occ,
        peak_eligible: peak_queue,
        min_vacancy: min_vac,
        peak_receive_rank: peak_recv,
        peak_receive_count: peak_rc,
        snapshots,
        completions: completed
            .into_iter()
            .map(|((tick, mark), rank)| Completion { tick, mark, rank })
            .collect(),
        residual: rem
            .into_iter()
            .map(|((link, mark), rank)| Residual { link, mark, rank })
            .collect(),
    };
    Ok(NetworkRun {
        case,
        segments: k,
        step_ticks: step,
        history: mode,
        history_slots: slots,
        history_bytes: slots * std::mem::size_of::<Totals>(),
        cell_ticks: n as u64 * steps as u64,
        peak_cell_rows: peak_rows,
        physical,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn marked_physical_partition_exact() {
        for case in CASES {
            let a = run(case, 1, 4, HistoryMode::Full).unwrap();
            let b = run(case, 8, 4, HistoryMode::Ring).unwrap();
            assert_eq!(a.physical, b.physical);
            assert_eq!(
                a.physical.released_count,
                if case == Case::Pulse {
                    MASS_PER_VEH / 2
                } else {
                    300 * MASS_PER_VEH
                }
            );
            assert!(b.history_bytes < a.history_bytes * 8);
        }
    }
}
