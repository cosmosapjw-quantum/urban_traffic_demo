//! G09 whole-carrier slot adapter over the selected G08 conditional marked clock.
//! Research-only; no new mobility law or fractional bus crossing.
use super::*;
use g08::{Arm, Clock};
use std::collections::BTreeSet;

pub const IDENTITY: &str = "akm2-p1-conditional-marked-clock-eta8-v0";
pub const LENGTH: [u64; 12] = [150, 60, 60, 130, 130, 80, 150, 60, 60, 130, 130, 80];
pub const COMPACT_LENGTH: [u64; 12] = [80, 40, 40, 80, 80, 40, 80, 40, 40, 80, 80, 40];
pub const TAIL: [&str; 12] = ["s", "x", "u", "x", "v", "z", "x", "u", "z", "v", "z", "d"];
pub const HEAD: [&str; 12] = ["x", "u", "z", "v", "z", "d", "s", "x", "u", "x", "v", "z"];
pub const IDS: [&str; 12] = [
    "approach",
    "bridge",
    "upper_exit",
    "long",
    "lower_exit",
    "exit",
    "r_approach",
    "r_bridge",
    "r_upper_exit",
    "r_long",
    "r_lower_exit",
    "r_exit",
];
pub const PATHS: [[usize; 4]; 4] = [[0, 1, 2, 5], [0, 3, 4, 5], [11, 8, 7, 6], [11, 10, 9, 6]];
pub const XY: [(&str, [f64; 2]); 6] = [
    ("s", [0., 0.]),
    ("x", [150., 0.]),
    ("u", [200., 30.]),
    ("v", [200., -80.]),
    ("z", [250., 0.]),
    ("d", [330., 0.]),
];
fn can_transfer(m: Mark, available: u64, send: bool, receive: bool) -> Result<bool> {
    Ok(send && receive && available >= m.footprint()? * Q)
}
#[cfg(test)]
mod gate_tests {
    use super::*;
    #[test]
    fn atomic_bus_cannot_use_car_footprint_or_partial_credit() {
        let b = Mark {
            birth: 0,
            route: 0,
            class: 1,
            speed: 7,
        };
        assert!(!can_transfer(b, 8 * Q - 1, true, true).unwrap());
        assert!(can_transfer(b, 8 * Q, true, true).unwrap());
        assert!(!can_transfer(b, 8 * Q, true, false).unwrap());
        assert!(!can_transfer(b, 8 * Q, false, true).unwrap());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub id: u64,
    pub route: u8,
    pub class: u8,
    pub speed: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carrier {
    pub id: u64,
    pub mark: Mark,
    pub position: usize,
    pub entered: Option<u64>,
    pub done: Option<u64>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    pub id: u64,
    pub mark: Mark,
    pub edge: usize,
    pub entered: u64,
    pub exited: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrival {
    pub id: u64,
    pub tick: u64,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FleetSample {
    pub tick: u64,
    pub released: u64,
    pub pending: u64,
    pub resident: u64,
    pub completed: u64,
    pub credits: Vec<[u64; 3]>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FleetReport {
    pub step_ticks: u64,
    pub next_tick: u64,
    pub carriers: Vec<Carrier>,
    pub passages: Vec<Passage>,
    pub samples: Vec<FleetSample>,
    pub clocks: Vec<g08::ClockReceipt>,
    pub max_occupied: Vec<u64>,
    pub peak_rows: usize,
    pub work: Work,
    pub checked_ticks: u64,
    pub drained: bool,
    pub credit_drained: bool,
    pub shared_class_ticks: u64,
}
pub struct Fleet {
    step: u64,
    next_tick: u64,
    cells: Vec<Cell>,
    owners: BTreeMap<Mark, Carrier>,
    ids: BTreeSet<u64>,
    pending: VecDeque<Mark>,
    passages: Vec<Passage>,
    samples: Vec<FleetSample>,
    work: Work,
    max_occupied: Vec<u64>,
    peak_rows: usize,
    checked: u64,
    shared_class_ticks: u64,
    segments: usize,
    max_speed: u64,
    paths: Vec<Vec<usize>>,
    incident: Option<(u64, u64)>,
    macro_passages: Vec<Passage>,
    macro_entered: BTreeMap<Mark, u64>,
}
impl Fleet {
    pub fn new(step: u64) -> Result<Self> {
        Self::with_geometry(step, 1, false, Some((80, 160)))
    }
    pub fn with_geometry(
        step: u64,
        segments: usize,
        compact: bool,
        incident: Option<(u64, u64)>,
    ) -> Result<Self> {
        if !matches!(step, 1 | 2 | 4 | 8)
            || !matches!(segments, 1 | 2 | 4)
            || incident.is_some_and(|(a, b)| a >= b || b > 1800)
        {
            return Err("invalid fleet layout".into());
        }
        for p in PATHS {
            for w in p.windows(2) {
                if HEAD[w[0]] != TAIL[w[1]] {
                    return Err("illegal authored path".into());
                }
            }
        }
        let lengths = if compact { COMPACT_LENGTH } else { LENGTH };
        let mut cells = Vec::new();
        for l in lengths {
            if l % segments as u64 != 0 || l / (segments as u64) < 8 {
                return Err("atomic carrier cannot fit cell".into());
            }
            for _ in 0..segments {
                let mut c = Cell::new(l, segments as u64, step, None)?;
                c.clock = Some(Clock::new(Arm::P1Eta8));
                cells.push(c);
            }
        }
        let paths = PATHS
            .iter()
            .map(|p| {
                p.iter()
                    .flat_map(|&i| (0..segments).map(move |j| i * segments + j))
                    .collect()
            })
            .collect();
        Ok(Self {
            step,
            next_tick: 0,
            cells,
            owners: BTreeMap::new(),
            ids: BTreeSet::new(),
            pending: VecDeque::new(),
            passages: vec![],
            samples: vec![],
            work: Work::default(),
            max_occupied: vec![0; 12 * segments],
            peak_rows: 0,
            checked: 0,
            shared_class_ticks: 0,
            segments,
            max_speed: if compact { 16 } else { 15 },
            paths,
            incident,
            macro_passages: vec![],
            macro_entered: BTreeMap::new(),
        })
    }
    pub fn macro_passages(&self) -> &[Passage] {
        if self.segments == 1 {
            &self.passages
        } else {
            &self.macro_passages
        }
    }
    pub fn passages(&self) -> &[Passage] {
        &self.passages
    }
    pub fn next_tick(&self) -> u64 {
        self.next_tick
    }
    fn sample(&self, t: u64) -> FleetSample {
        let completed = self.owners.values().filter(|x| x.done.is_some()).count() as u64;
        let pending = self.pending.len() as u64;
        let resident = self.cells.iter().map(|x| x.mass / Q).sum();
        FleetSample {
            tick: t,
            released: self.owners.len() as u64,
            pending,
            resident,
            completed,
            credits: self
                .cells
                .iter()
                .map(|x| [x.available, x.occupied, x.inflight])
                .collect(),
        }
    }
    fn full_check(&self) -> Result<()> {
        let mut seen = BTreeSet::new();
        for &m in &self.pending {
            let x = self.owners.get(&m).ok_or("unknown pending mark")?;
            if x.entered.is_some() || x.done.is_some() || !seen.insert(m) {
                return Err("pending owner invariant".into());
            }
        }
        for (i, c) in self.cells.iter().enumerate() {
            c.full_check()?;
            for ((_, m), n) in c
                .ready
                .iter()
                .chain(c.clock.iter().flat_map(|x| x.travel.iter()))
            {
                let o = self.owners.get(m).ok_or("unknown road mark")?;
                if *n != Q
                    || o.done.is_some()
                    || o.entered.is_none()
                    || self.paths[m.route as usize][o.position] != i
                    || !seen.insert(*m)
                {
                    return Err("road owner invariant".into());
                }
            }
        }
        for (&m, x) in &self.owners {
            if x.done.is_some() && !seen.insert(m) {
                return Err("completed owner still active".into());
            }
            if !seen.contains(&m) {
                return Err("owner not accounted".into());
            }
        }
        if self.segments > 1
            && self.macro_entered.len()
                != self.cells.iter().map(|c| c.mass / Q).sum::<u64>() as usize
        {
            return Err("macro entry owner mismatch".into());
        }
        if seen.len() != self.ids.len() {
            return Err("owner identity count".into());
        }
        Ok(())
    }
    fn release(&mut self, t: u64, rs: &[Release]) -> Result<()> {
        let mut staged = Vec::new();
        let mut ms = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for r in rs {
            if t % TICKS != 0
                || r.route as usize >= PATHS.len()
                || r.speed == 0
                || r.speed > self.max_speed
                || r.class > 1
            {
                return Err("invalid authored carrier release".into());
            }
            let m = Mark {
                birth: t,
                route: r.route,
                class: r.class,
                speed: r.speed,
            };
            if self.owners.contains_key(&m)
                || self.ids.contains(&r.id)
                || !ms.insert(m)
                || !ids.insert(r.id)
            {
                return Err("duplicate immutable carrier mark or id".into());
            }
            staged.push((m, r.id));
        }
        staged.sort();
        for (m, id) in staged {
            self.ids.insert(id);
            self.owners.insert(
                m,
                Carrier {
                    id,
                    mark: m,
                    position: 0,
                    entered: None,
                    done: None,
                },
            );
            self.pending.push_back(m);
        }
        Ok(())
    }
    /// t is the start of a physical lattice interval. Gates are available at
    /// integer seconds only, independent of dt. All arrivals are actual sink transfers.
    pub fn step(&mut self, t: u64, rs: &[Release]) -> Result<Vec<Arrival>> {
        if t != self.next_tick {
            return Err("nonmonotone fleet clock".into());
        }
        let pre = self.cells.iter().map(|c| c.occupied).collect::<Vec<_>>();
        self.release(t, rs)?;
        for c in &mut self.cells {
            c.mature(t)?;
            g08::promote(c, t)?;
        }
        let mut arrivals = Vec::new();
        if t % TICKS == 0 {
            let mut recv = vec![true; self.cells.len()];
            let mut send = vec![true; self.cells.len()];
            if self
                .incident
                .is_some_and(|(a, b)| (a * TICKS..b * TICKS).contains(&t))
            {
                recv[self.segments] = false;
            }
            // Fixed ascending edge priority; positive threshold prevents relay.
            for i in 0..self.cells.len() {
                let Some((&(due, m), &n)) = self.cells[i].ready.first_key_value() else {
                    continue;
                };
                if due > t {
                    continue;
                }
                if n != Q {
                    return Err("partial physical carrier".into());
                }
                let owner = self.owners.get(&m).ok_or("missing carrier owner")?;
                let pos = owner.position;
                if self.paths[m.route as usize][pos] != i {
                    return Err("occupied route mismatch".into());
                }
                let next = self.paths[m.route as usize].get(pos + 1).copied();
                let room = next.map_or(u64::MAX, |j| self.cells[j].available);
                if !can_transfer(m, room, send[i], next.is_none_or(|j| recv[j]))? {
                    continue;
                }
                let taken = self.cells[i].take(t, Q, room)?;
                if taken != vec![(m, Q)] {
                    return Err("atomic transfer violated".into());
                }
                send[i] = false;
                let o = self.owners.get_mut(&m).unwrap();
                self.passages.push(Passage {
                    id: o.id,
                    mark: m,
                    edge: i,
                    entered: o.entered.ok_or("missing entry")?,
                    exited: t,
                });
                if self.segments > 1 && i % self.segments == self.segments - 1 {
                    let entered = self.macro_entered.remove(&m).ok_or("missing macro entry")?;
                    self.macro_passages.push(Passage {
                        id: o.id,
                        mark: m,
                        edge: i / self.segments,
                        entered,
                        exited: t,
                    });
                    if next.is_some() {
                        self.macro_entered.insert(m, t);
                    }
                }
                if let Some(j) = next {
                    if j / self.segments != i / self.segments
                        && HEAD[i / self.segments] != TAIL[j / self.segments]
                    {
                        return Err("illegal carrier turn".into());
                    }
                    self.cells[j].admit(
                        &taken,
                        t,
                        self.step,
                        SpeedModel::Exact,
                        Backend::Direct,
                        &mut self.work,
                    )?;
                    recv[j] = false;
                    o.position += 1;
                    o.entered = Some(t);
                } else {
                    o.done = Some(t);
                    arrivals.push(Arrival { id: o.id, tick: t });
                }
            }
            let mut retained = VecDeque::new();
            let mut blocked = vec![false; self.cells.len()];
            while let Some(m) = self.pending.pop_front() {
                let i = self.paths[m.route as usize][0];
                if blocked[i] || !can_transfer(m, self.cells[i].available, true, recv[i])? {
                    blocked[i] = true;
                    retained.push_back(m);
                    continue;
                }
                self.cells[i].admit(
                    &[(m, Q)],
                    t,
                    self.step,
                    SpeedModel::Exact,
                    Backend::Direct,
                    &mut self.work,
                )?;
                recv[i] = false;
                self.owners.get_mut(&m).unwrap().entered = Some(t);
                if self.segments > 1 {
                    self.macro_entered.insert(m, t);
                }
            }
            self.pending = retained;
        }
        let mut shared = false;
        for (i, c) in self.cells.iter().enumerate() {
            c.check()?;
            if c.mass % Q != 0 {
                return Err("noninteger vehicle stock".into());
            }
            self.max_occupied[i] = self.max_occupied[i].max(c.occupied);
            // Count a tick once if any link has both classes physically resident.
            if !shared && c.mass >= 2 * Q {
                let mut flags = [false; 2];
                for (_, m) in c
                    .ready
                    .keys()
                    .chain(c.clock.iter().flat_map(|x| x.travel.keys()))
                {
                    flags[m.class as usize] = true;
                    if flags[0] && flags[1] {
                        shared = true;
                        break;
                    }
                }
            }
        }
        self.shared_class_ticks += u64::from(shared);
        let sample = self.sample(t);
        if sample.released != sample.pending + sample.resident + sample.completed {
            return Err("fleet mass ledger".into());
        }
        self.peak_rows = self.peak_rows.max(
            self.pending.len()
                + self
                    .cells
                    .iter()
                    .map(|c| {
                        c.ready.len() + c.credits.len() + c.clock.as_ref().unwrap().travel.len()
                    })
                    .sum::<usize>(),
        );
        self.checked += 1;
        if t % (60 * TICKS) == 0 {
            self.full_check()?;
            self.samples.push(sample);
        }
        for (c, occ) in self.cells.iter_mut().zip(pre) {
            g08::advance_cell(c, t, self.step, occ, t % (60 * TICKS) == 0)?;
        }
        self.next_tick += self.step;
        Ok(arrivals)
    }
    pub fn report(&self) -> Result<FleetReport> {
        self.full_check()?;
        let last = self.sample(self.next_tick);
        let mut samples = self.samples.clone();
        samples.push(last.clone());
        Ok(FleetReport {
            step_ticks: self.step,
            next_tick: self.next_tick,
            carriers: self.owners.values().cloned().collect(),
            passages: self.passages.clone(),
            samples,
            clocks: self
                .cells
                .iter()
                .map(|c| c.clock.as_ref().unwrap().receipt())
                .collect(),
            max_occupied: self.max_occupied.clone(),
            peak_rows: self.peak_rows,
            work: self.work,
            checked_ticks: self.checked,
            drained: last.released == last.completed,
            credit_drained: self.cells.iter().all(|c| c.inflight == 0),
            shared_class_ticks: self.shared_class_ticks,
        })
    }
}
#[cfg(test)]
mod fleet_tests {
    use super::*;
    #[test]
    fn two_carrier_classes_share_selected_clock_and_complete() {
        let mut f = Fleet::new(8).unwrap();
        let rs = [
            Release {
                id: 0,
                route: 0,
                class: 0,
                speed: 15,
            },
            Release {
                id: 1,
                route: 0,
                class: 1,
                speed: 7,
            },
        ];
        for t in (0..600 * TICKS).step_by(8) {
            f.step(t, if t == 0 { &rs } else { &[] }).unwrap();
        }
        let p = f.report().unwrap();
        assert!(p.drained && p.credit_drained && p.shared_class_ticks > 0);
        assert_eq!(p.carriers.len(), 2);
        assert_eq!(p.passages.len(), 8);
        assert!(p
            .clocks
            .iter()
            .all(|c| c.arm == Arm::P1Eta8 && c.min_u >= 1. / 3. - 1e-12));
    }
    #[test]
    fn reject_duplicate_carrier_before_mutation() {
        let mut f = Fleet::new(8).unwrap();
        let r = Release {
            id: 0,
            route: 0,
            class: 0,
            speed: 15,
        };
        assert!(f.step(0, &[r, r]).is_err());
        assert_eq!(f.next_tick(), 0);
        assert!(f.owners.is_empty());
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    #[test]
    fn compact_subdivision_keeps_physical_length_and_macro_passage() {
        let mut f = Fleet::with_geometry(8, 4, true, None).unwrap();
        let rs = [Release {
            id: 0,
            route: 0,
            class: 1,
            speed: 7,
        }];
        for t in (0..600 * TICKS).step_by(8) {
            f.step(t, if t == 0 { &rs } else { &[] }).unwrap();
        }
        let r = f.report().unwrap();
        assert!(r.drained && r.credit_drained);
        assert_eq!(r.clocks.len(), 48);
        assert_eq!(r.passages.len(), 16);
        assert_eq!(f.macro_passages().len(), 4);
        assert_eq!(
            f.macro_passages()
                .iter()
                .map(|x| x.edge)
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 5]
        );
        assert_eq!(r.samples[0].credits[0].iter().sum::<u64>(), 80 * Q / 4);
    }
}
