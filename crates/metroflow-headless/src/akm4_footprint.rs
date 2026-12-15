//! AKM4 cycle03: ordered finite-acceleration reference with real downstream rank observation.
//! Not a production closure. K05 spans and K04 aligned Delay are actual consumers.
use crate::akm3::finite_volume::{Delay, HistoryMode, RANK_PER_M as Q};
use crate::akm3::owner_checkpoint::{append, take, Representation, Span};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::VecDeque, fs, path::Path};
type Res<T> = Result<T, String>;
const H: u64 = 600;
const J: f64 = 10.;
const SINK: [f64; 2] = [40., 60.];
const LEN: [f64; 4] = [5., 8., 4., 6.];
const U: [f64; 4] = [4., 3., 4., 3.];
const CASES: [Case; 6] = [
    Case::Merge,
    Case::Diverge,
    Case::Mixed,
    Case::Reopening,
    Case::Blocked,
    Case::Closed,
];
const ID: &str = "akm4-footprint-reservation-v0";
fn need(ok: bool, msg: &str) -> Res<()> {
    if ok {
        Ok(())
    } else {
        Err(msg.into())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Case {
    Merge,
    Diverge,
    Mixed,
    Reopening,
    Blocked,
    Closed,
}
impl Case {
    fn name(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Diverge => "diverge",
            Self::Mixed => "mixed",
            Self::Reopening => "reopening",
            Self::Blocked => "blocked",
            Self::Closed => "closed",
        }
    }
    fn parse(s: &str) -> Res<Self> {
        CASES
            .into_iter()
            .find(|x| x.name() == s)
            .ok_or("unknown case".into())
    }
    fn lanes(self) -> usize {
        if self == Self::Diverge {
            1
        } else {
            2
        }
    }
    fn route(self, l: usize, k: usize) -> usize {
        if self == Self::Merge {
            0
        } else {
            (l + k) % 2
        }
    }
    fn allows(self, l: usize, o: usize, t: u64, d: u64) -> bool {
        match self {
            Self::Closed => false,
            Self::Blocked => o != 0,
            Self::Reopening => !(l == 1 && t < 8 * d || o == 0 && t >= 12 * d && t < 35 * d),
            _ => true,
        }
    }
    fn open_time(self) -> Option<u64> {
        match self {
            Self::Closed | Self::Blocked => None,
            Self::Reopening => Some(35),
            _ => Some(0),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Policy {
    Whole,
    Partial,
}
impl Policy {
    fn parse(s: &str) -> Res<Self> {
        match s {
            "whole" => Ok(Self::Whole),
            "partial" => Ok(Self::Partial),
            _ => Err("unknown policy".into()),
        }
    }
}
fn can_receive(partial: bool, tail_rear: Option<f64>, sink: f64, length: f64, u: f64) -> bool {
    if !partial {
        return tail_rear.is_none();
    }
    tail_rear.unwrap_or(sink) >= J + length + 2. * u + 1.
}
// Exact integer floor of Q times positive finite binary64 in this bounded fixture.
fn dyadic_rank(x: f64) -> u64 {
    let bits = x.to_bits();
    let e = ((bits >> 52) & 2047) as i32;
    let sig = (bits & ((1u64 << 52) - 1)) | if e == 0 { 0 } else { 1u64 << 52 };
    let exp = if e == 0 { -1074 } else { e - 1023 - 52 };
    let n = sig as u128 * Q as u128;
    if exp >= 0 {
        (n << exp as u32) as u64
    } else {
        n.checked_shr((-exp) as u32).unwrap_or(0) as u64
    }
}
fn prefix(x: f64, b: f64, l: f64) -> u64 {
    if x <= b {
        0
    } else if x >= b + l {
        l as u64 * Q
    } else {
        // b<=x<=b+l<2b; subtraction exact by Sterbenz.
        dyadic_rank(x - b).min(l as u64 * Q - 1)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
    tick: u64,
    x: f64,
    v: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Owner {
    id: usize,
    lane: usize,
    out: usize,
    length: f64,
    u: f64,
    x: f64,
    v: f64,
    grant: Option<Grant>,
    leader: Option<usize>,
    grant_tail_rear: Option<f64>,
    front: Option<u64>,
    clear: Option<u64>,
    done: Option<u64>,
    a: u64,
    b: u64,
}
impl Owner {
    fn total(&self) -> u64 {
        self.length as u64 * Q
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    tick: u64,
    owner: usize,
    out: usize,
    enter: u64,
    leave: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct State {
    case: Case,
    policy: Policy,
    den: u64,
    tick: u64,
    rr: usize,
    owners: Vec<Owner>,
    order: [Vec<usize>; 2],
    live: [VecDeque<Span>; 2],
    min_cone_m: f64,
    peak_live: usize,
    peak_out_live: [usize; 2],
    peak_rank: [u64; 2],
    leader_grants: u64,
    active_closed_owner_ticks: u64,
}
impl State {
    fn new(case: Case, policy: Policy, den: u64) -> Res<Self> {
        need([4, 8, 16].contains(&den), "invalid dt")?;
        let mut owners = Vec::new();
        for l in 0..case.lanes() {
            let mut x = 0.;
            for k in 0..4 {
                owners.push(Owner {
                    id: owners.len(),
                    lane: l,
                    out: case.route(l, k),
                    length: LEN[k],
                    u: U[k],
                    x,
                    v: 0.,
                    grant: None,
                    leader: None,
                    grant_tail_rear: None,
                    front: None,
                    clear: None,
                    done: None,
                    a: 0,
                    b: 0,
                });
                x -= LEN[k];
            }
        }
        let s = Self {
            case,
            policy,
            den,
            tick: 0,
            rr: 0,
            owners,
            order: [vec![], vec![]],
            live: [VecDeque::new(), VecDeque::new()],
            min_cone_m: 0.,
            peak_live: 0,
            peak_out_live: [0; 2],
            peak_rank: [0; 2],
            leader_grants: 0,
            active_closed_owner_ticks: 0,
        };
        s.validate()?;
        Ok(s)
    }
    fn gap_wait(&self, i: usize) -> f64 {
        let o = &self.owners[i];
        let h = -o.x;
        if i % 4 == 0 {
            h
        } else {
            h.min(self.owners[i - 1].x - self.owners[i - 1].length - o.x)
        }
    }
    fn tail(&self, j: usize) -> Option<usize> {
        self.order[j]
            .iter()
            .rev()
            .copied()
            .find(|&i| self.owners[i].done.is_none())
    }
    fn head(&self, l: usize) -> Option<usize> {
        self.owners
            .iter()
            .position(|o| o.lane == l && o.grant.is_none())
    }
    fn validate(&self) -> Res<f64> {
        need(
            [4, 8, 16].contains(&self.den) && self.tick <= H * self.den && self.rr < 2,
            "clock",
        )?;
        need(self.owners.len() == 4 * self.case.lanes(), "source shape")?;
        // Validate immutable lengths and routes before derived rank arithmetic.
        for (i, o) in self.owners.iter().enumerate() {
            need(
                o.id == i
                    && o.lane == i / 4
                    && o.out == self.case.route(i / 4, i % 4)
                    && o.length == LEN[i % 4]
                    && o.u == U[i % 4],
                "immutable mark",
            )?;
        }
        let mut min = 0.0f64;
        let mut tokens = 0;
        let mut seen = vec![false; self.owners.len()];
        for j in 0..2 {
            let mut last_grant = None;
            let mut prev = None;
            let mut a_tail = false;
            let mut b_tail = false;
            let mut expected = VecDeque::new();
            let mut occupancy = 0;
            for &i in &self.order[j] {
                need(i < seen.len() && !seen[i], "invalid grant order")?;
                seen[i] = true;
                let o = &self.owners[i];
                let g = o.grant.as_ref().ok_or("ungranted order")?;
                need(
                    o.out == j && last_grant.is_none_or(|t| t < g.tick),
                    "grant order time",
                )?;
                last_grant = Some(g.tick);
                if let Some(p) = o.leader {
                    need(Some(p) == prev, "leader not immediate grant predecessor")?;
                    let r = o.grant_tail_rear.ok_or("missing tail")?;
                    need(
                        self.policy == Policy::Partial
                            && can_receive(true, Some(r), SINK[j], o.length, o.u),
                        "unsafe stored grant",
                    )?;
                } else {
                    need(o.grant_tail_rear.is_none(), "tail without leader")?;
                }
                prev = Some(i);
                let total = o.total();
                need(o.b <= o.a && o.a <= total, "rank owner bounds")?;
                need(!a_tail || o.a == 0, "entry not prefix")?;
                need(!b_tail || o.b == 0, "exit not prefix")?;
                a_tail |= o.a < total;
                b_tail |= o.b < total;
                if o.b < o.a {
                    append(
                        &mut expected,
                        Span {
                            owner: i,
                            lo: o.b,
                            hi: o.a,
                        },
                        Representation::Compact,
                    )?;
                }
                occupancy += o.a - o.b;
            }
            need(
                occupancy <= (SINK[j] - J) as u64 * Q && expected == self.live[j],
                "physical rank capacity/queue mismatch",
            )?;
            if self.policy == Policy::Whole {
                need(
                    self.order[j]
                        .iter()
                        .filter(|&&i| self.owners[i].done.is_none())
                        .count()
                        <= 1,
                    "whole lock",
                )?;
            }
        }
        for (i, o) in self.owners.iter().enumerate() {
            need(
                o.x.is_finite() && o.v.is_finite() && o.v >= -1e-12 && o.v <= o.u + 1e-12,
                "motion domain",
            )?;
            need(
                o.a == prefix(o.x, J, o.length) && o.b == prefix(o.x, SINK[o.out], o.length),
                "rank geometry",
            )?;
            if let Some(g) = &o.grant {
                need(
                    seen[i]
                        && g.tick <= self.tick
                        && g.x.is_finite()
                        && g.v.is_finite()
                        && g.x + 2. * g.v <= 1e-10
                        && self.case.allows(o.lane, o.out, g.tick, self.den),
                    "grant contract",
                )?;
                if i % 4 != 0 {
                    need(
                        self.owners[i - 1].clear.is_some_and(|t| t <= g.tick),
                        "lane FIFO",
                    )?;
                }
                need(
                    o.front.is_some() == (o.x > 0.)
                        && o.clear.is_some() == (o.x - o.length >= J)
                        && o.done.is_some() == (o.x - o.length >= SINK[o.out]),
                    "physical events",
                )?;
                if let Some(t) = o.front {
                    need(t > g.tick && t <= self.tick, "front time")?;
                }
                if let Some(t) = o.clear {
                    need(
                        o.front.is_some_and(|f| f <= t) && t <= self.tick,
                        "clear time",
                    )?;
                } else {
                    tokens += 1;
                }
                if let Some(t) = o.done {
                    need(
                        o.clear.is_some_and(|c| c <= t) && t <= self.tick,
                        "sink time",
                    )?;
                }
                need(
                    o.done.is_some() == (o.b == o.total()),
                    "whole owner completion",
                )?;
                if o.done.is_none() {
                    if let Some(p) = o.leader {
                        let l = &self.owners[p];
                        if l.done.is_none() {
                            let h = l.x - l.length - o.x - 2. * o.v;
                            min = min.min(h);
                            need(h >= -1e-10, "downstream leader cone")?;
                        }
                    }
                }
            } else {
                need(
                    !seen[i]
                        && o.front.is_none()
                        && o.clear.is_none()
                        && o.done.is_none()
                        && o.a == 0
                        && o.b == 0
                        && o.leader.is_none(),
                    "waiting ledger",
                )?;
                let h = self.gap_wait(i) - 2. * o.v;
                min = min.min(h);
                need(h >= -1e-10, "waiting cone")?;
            }
        }
        need(tokens <= 1, "conflict token")?;
        Ok(min)
    }
    fn step(&mut self) -> Res<Vec<Event>> {
        need(self.tick < H * self.den, "past horizon")?;
        let mut next = self.clone();
        if !self
            .owners
            .iter()
            .any(|o| o.grant.is_some() && o.clear.is_none())
        {
            if let Some(i) = [self.rr, 1 - self.rr]
                .into_iter()
                .filter_map(|l| self.head(l))
                .find(|&i| {
                    let o = &self.owners[i];
                    let r = self
                        .tail(o.out)
                        .map(|p| self.owners[p].x - self.owners[p].length);
                    self.case.allows(o.lane, o.out, self.tick, self.den)
                        && can_receive(
                            self.policy == Policy::Partial,
                            r,
                            SINK[o.out],
                            o.length,
                            o.u,
                        )
                })
            {
                let o = &mut next.owners[i];
                let p = self.tail(o.out);
                let r = p.map(|p| self.owners[p].x - self.owners[p].length);
                if let Some(r) = r {
                    need(r - o.x - 2. * o.v >= -1e-10, "handoff cone")?;
                    next.leader_grants += 1;
                }
                o.grant = Some(Grant {
                    tick: self.tick,
                    x: o.x,
                    v: o.v,
                });
                o.leader = p;
                o.grant_tail_rear = r;
                next.order[o.out].push(i);
                next.rr = 1 - o.lane;
            }
        }
        let dt = 1. / self.den as f64;
        next.tick += 1;
        for i in 0..self.owners.len() {
            let old = &self.owners[i];
            let o = &mut next.owners[i];
            if old.done.is_some() {
                continue;
            }
            let w = if o.grant.is_some() {
                if let Some(p) = o.leader {
                    let l = &self.owners[p];
                    if l.done.is_none() {
                        ((l.x - l.length - old.x) / 4.).clamp(0., old.u)
                    } else {
                        old.u
                    }
                } else {
                    old.u
                }
            } else {
                (self.gap_wait(i) / 4.).clamp(0., old.u)
            };
            let a = (w - old.v).clamp(-4., 2.);
            o.x = old.x + dt * old.v;
            o.v = old.v + dt * a;
            need(o.x >= old.x, "reverse motion")?;
            if o.grant.is_some() {
                if !self.case.allows(o.lane, o.out, self.tick, self.den) {
                    next.active_closed_owner_ticks += 1;
                }
                if o.front.is_none() && o.x > 0. {
                    o.front = Some(next.tick);
                }
                if o.clear.is_none() && o.x - o.length >= J {
                    o.clear = Some(next.tick);
                }
                if o.done.is_none() && o.x - o.length >= SINK[o.out] {
                    o.done = Some(next.tick);
                }
            }
            o.a = prefix(o.x, J, o.length);
            o.b = prefix(o.x, SINK[o.out], o.length);
            need(
                o.a >= old.a && o.b >= old.b && o.b <= old.a,
                "nonmonotone or same-tick rank relay",
            )?;
        }
        let mut events = Vec::new();
        for j in 0..2 {
            // All exits from old-state spans first, never from newly entered footprint.
            for &i in &next.order[j] {
                let a = &self.owners[i];
                let b = &next.owners[i];
                let n = b.b - a.b;
                if n > 0 {
                    let p = take(&mut next.live[j], n)?;
                    need(
                        p == Span {
                            owner: i,
                            lo: a.b,
                            hi: b.b,
                        },
                        "rank exit owner/prefix",
                    )?;
                }
            }
            for &i in &next.order[j] {
                let a = &self.owners[i];
                let b = &next.owners[i];
                let n = b.a - a.a;
                if n > 0 {
                    append(
                        &mut next.live[j],
                        Span {
                            owner: i,
                            lo: a.a,
                            hi: b.a,
                        },
                        Representation::Compact,
                    )?;
                }
                if n > 0 || b.b > a.b {
                    events.push(Event {
                        tick: next.tick,
                        owner: i,
                        out: j,
                        enter: n,
                        leave: b.b - a.b,
                    });
                }
            }
            let n = next.order[j]
                .iter()
                .filter(|&&i| next.owners[i].done.is_none())
                .count();
            next.peak_out_live[j] = next.peak_out_live[j].max(n);
            next.peak_rank[j] = next.peak_rank[j].max(next.live[j].iter().map(|p| p.len()).sum());
        }
        next.peak_live = next.peak_live.max(
            next.owners
                .iter()
                .filter(|o| o.grant.is_some() && o.done.is_none())
                .count(),
        );
        next.min_cone_m = next.min_cone_m.min(next.validate()?);
        *self = next;
        Ok(events)
    }
    fn complete(&self) -> bool {
        self.owners.iter().all(|o| o.done.is_some())
    }
    fn bound(&self) -> Option<f64> {
        let t = self.case.open_time()? as f64;
        let q = self
            .owners
            .iter()
            .map(|o| {
                let x0 = -LEN[..o.id % 4].iter().sum::<f64>();
                o.u / (2. * 2.0f64.min(o.u / 2.)) + 2. * (SINK[o.out] + o.length - x0) / o.u
            })
            .fold(0., f64::max);
        Some(t + self.owners.len() as f64 * (q + 3. / self.den as f64))
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sim {
    state: State,
    events: Vec<Event>,
}
impl Sim {
    fn new(c: Case, p: Policy, d: u64) -> Res<Self> {
        Ok(Self {
            state: State::new(c, p, d)?,
            events: vec![],
        })
    }
    fn advance(&mut self, end: u64, skip: bool) -> Res<u64> {
        need(
            end >= self.state.tick && end <= H * self.state.den,
            "horizon",
        )?;
        let mut executed = 0;
        while self.state.tick < end {
            if skip && self.state.complete() {
                self.state.tick = end;
                break;
            }
            self.events.extend(self.state.step()?);
            executed += 1;
        }
        Ok(executed)
    }
}
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Run {
    case: Case,
    policy: Policy,
    den: u64,
    source: usize,
    completed: usize,
    censored: usize,
    source_rank: u64,
    entered_rank: u64,
    exited_rank: u64,
    live_rank: u64,
    drain_s: Option<f64>,
    bound_s: Option<f64>,
    physical: State,
    events: Vec<Event>,
}
fn receipt(s: Sim) -> Res<Run> {
    let x = s.state;
    need(x.tick == H * x.den, "incomplete horizon")?;
    x.validate()?;
    let source = x.owners.len();
    let completed = x.owners.iter().filter(|o| o.done.is_some()).count();
    let total = x.owners.iter().map(|o| o.total()).sum::<u64>();
    let a = x.owners.iter().map(|o| o.a).sum::<u64>();
    let b = x.owners.iter().map(|o| o.b).sum::<u64>();
    let live = x.live.iter().flatten().map(|p| p.len()).sum::<u64>();
    need(b <= a && a <= total && a - b == live, "source partition")?;
    let drain = if completed == source {
        x.owners
            .iter()
            .filter_map(|o| o.done)
            .max()
            .map(|t| t as f64 / x.den as f64)
    } else {
        None
    };
    let bound = x.bound();
    if let Some(lim) = bound {
        need(drain.is_some_and(|d| d <= lim), "drain bound")?;
    }
    Ok(Run {
        case: x.case,
        policy: x.policy,
        den: x.den,
        source,
        completed,
        censored: source - completed,
        source_rank: total,
        entered_rank: a,
        exited_rank: b,
        live_rank: live,
        drain_s: drain,
        bound_s: bound,
        physical: x,
        events: s.events,
    })
}
fn run(c: Case, p: Policy, d: u64, skip: bool) -> Res<(Run, u64)> {
    let mut s = Sim::new(c, p, d)?;
    let n = s.advance(H * d, skip)?;
    Ok((receipt(s)?, n))
}
fn stamp(o: &Owner, k: usize) -> Option<u64> {
    match k {
        0 => o.front,
        1 => o.clear,
        _ => o.done,
    }
}
fn counts(r: &Run, k: usize) -> Vec<u64> {
    let mut h = vec![0; H as usize * 16 + 1];
    for o in &r.physical.owners {
        if let Some(t) = stamp(o, k) {
            h[(t * 16 / r.den) as usize] += 1;
        }
    }
    for i in 1..h.len() {
        h[i] += h[i - 1]
    }
    h
}
fn rank_curve(r: &Run, k: usize) -> Vec<u64> {
    let mut h = vec![0; H as usize * 16 + 1];
    for e in &r.events {
        h[(e.tick * 16 / r.den) as usize] += if k == 0 { e.enter } else { e.leave };
    }
    for i in 1..h.len() {
        h[i] += h[i - 1]
    }
    h
}
fn maxdiff(a: &[u64], b: &[u64]) -> u64 {
    a.iter()
        .zip(b)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}
fn p95(v: &mut [u64]) -> Option<f64> {
    if v.is_empty() {
        None
    } else {
        v.sort_unstable();
        Some(v[(95 * v.len()).div_ceil(100) - 1] as f64 / 16.)
    }
}
fn compare(a: &Run, b: &Run) -> Value {
    let c: Vec<_> = (0..3)
        .map(|k| maxdiff(&counts(a, k), &counts(b, k)) as f64 / a.source as f64)
        .collect();
    let q: Vec<_> = (0..2)
        .map(|k| maxdiff(&rank_curve(a, k), &rank_curve(b, k)) as f64 / a.source_rank as f64)
        .collect();
    let mut err = vec![];
    let mut rf = vec![];
    let mut unmatched = 0;
    let mut x = vec![];
    let mut y = vec![];
    for (u, v) in a.physical.owners.iter().zip(&b.physical.owners) {
        let t = u.done.map(|t| t * 16 / a.den);
        let s = v.done.map(|t| t * 16 / b.den);
        match (t, s) {
            (Some(t), Some(s)) => {
                err.push(t.abs_diff(s));
                rf.push(s)
            }
            (None, None) => {}
            _ => unmatched += 1,
        }
        x.push(t.unwrap_or(H * 16));
        y.push(s.unwrap_or(H * 16));
    }
    x.sort_unstable();
    y.sort_unstable();
    let w1 =
        x.iter().zip(&y).map(|(a, b)| a.abs_diff(*b)).sum::<u64>() as f64 / (16. * a.source as f64);
    let p = p95(&mut err);
    let lim = p95(&mut rf).map(|x| (x * 0.01).max(1.));
    json!({"case":a.case,"coarse_den":a.den,"fine_den":b.den,"source":a.source,
 "count_flux_sup_front_clear_sink":c,"cdf_sup":c[2],"cdf_pass":c[2]<=0.001,
 "rank_flux_sup_enter_exit":q,"count_flux_pass":c.iter().all(|x|*x<=0.001),"rank_flux_pass":q.iter().all(|x|*x<=0.001),
 "matched_completed":err.len(),"unmatched_completion":unmatched,"matched_p95_error_s":p,"p95_limit_s":lim,"p95_pass":p.zip(lim).map(|(p,l)|p<=l),"capped_w1_s":w1})
}
fn transfer(q: &mut VecDeque<Span>, n: u64) -> Res<Vec<Span>> {
    let mut left = n;
    let mut v = vec![];
    while left > 0 {
        let k = left.min(q.front().ok_or("short rank prefix")?.len());
        v.push(take(q, k)?);
        left -= k;
    }
    Ok(v)
}
fn k04(r: &Run) -> Res<Value> {
    need(r.den == 16, "K04 comparison fine only")?;
    let n = r.physical.owners.len();
    let mut ds = [
        Delay::new(30, 1, 2, (H * 16) as usize, HistoryMode::Ring)?,
        Delay::new(50, 1, 2, (H * 16) as usize, HistoryMode::Ring)?,
    ];
    let mut pending: [VecDeque<Span>; 2] = [VecDeque::new(), VecDeque::new()];
    let mut live: [VecDeque<Span>; 2] = [VecDeque::new(), VecDeque::new()];
    let mut offered = vec![0; n];
    let mut delivered = vec![0; n];
    let mut arrival = vec![None; n];
    let mut phys_a = [0u64; 2];
    let mut phys_b = [0u64; 2];
    let mut max_a = [0u64; 2];
    let mut max_b = [0u64; 2];
    let mut max_occ = [0u64; 2];
    let mut k = 0;
    for t in 1..=H * 16 {
        for j in 0..2 {
            let (d, s) = ds[j].budgets()?;
            let enter = s.min(pending[j].iter().map(|p| p.len()).sum());
            let leave = d.min(live[j].iter().map(|p| p.len()).sum());
            for p in transfer(&mut live[j], leave)? {
                need(p.lo == delivered[p.owner], "K04 delivery prefix")?;
                delivered[p.owner] = p.hi;
                if p.hi == r.physical.owners[p.owner].total() {
                    need(arrival[p.owner].is_none(), "duplicate owner completion")?;
                    arrival[p.owner] = Some(t);
                }
            }
            for p in transfer(&mut pending[j], enter)? {
                append(&mut live[j], p, Representation::Compact)?;
            }
            ds[j].commit(enter, leave)?;
            need(
                ds[j].occupied() == live[j].iter().map(|p| p.len()).sum::<u64>(),
                "K04 live occupancy",
            )?;
        }
        // Offered physical entry from committed tick is staged for next tick.
        while k < r.events.len() && r.events[k].tick == t {
            let e = &r.events[k];
            if e.enter > 0 {
                let lo = offered[e.owner];
                let hi = lo + e.enter;
                append(
                    &mut pending[e.out],
                    Span {
                        owner: e.owner,
                        lo,
                        hi,
                    },
                    Representation::Compact,
                )?;
                offered[e.owner] = hi;
            }
            phys_a[e.out] += e.enter;
            phys_b[e.out] += e.leave;
            k += 1;
        }
        for j in 0..2 {
            let pending_q = pending[j].iter().map(|p| p.len()).sum::<u64>();
            need(
                pending_q + ds[j].occupied() + ds[j].now.b == phys_a[j],
                "K04 offer partition",
            )?;
            max_a[j] = max_a[j].max(phys_a[j].abs_diff(ds[j].now.a));
            max_b[j] = max_b[j].max(phys_b[j].abs_diff(ds[j].now.b));
            max_occ[j] = max_occ[j].max((phys_a[j] - phys_b[j]).abs_diff(ds[j].occupied()));
        }
    }
    need(k == r.events.len(), "K04 missing events")?;
    let mut err = vec![];
    let mut unmatched = 0;
    let mut signed = vec![];
    for (o, t) in r.physical.owners.iter().zip(&arrival) {
        match (o.done, *t) {
            (Some(a), Some(b)) => {
                err.push(a.abs_diff(b));
                signed.push((b as i64 - a as i64) as f64 / 16.)
            }
            (None, None) => {}
            _ => unmatched += 1,
        }
    }
    let qsrc: [u64; 2] = std::array::from_fn(|j| {
        r.physical
            .owners
            .iter()
            .filter(|o| o.out == j)
            .map(|o| o.total())
            .sum()
    });
    let norm = |v: [u64; 2]| {
        (0..2)
            .map(|j| {
                if qsrc[j] == 0 {
                    None
                } else {
                    Some(v[j] as f64 / qsrc[j] as f64)
                }
            })
            .collect::<Vec<_>>()
    };
    Ok(
        json!({"case":r.case,"scope":"K04 actual Delay, conditional same offered entry stream, staged next tick; model+boundary convention difference",
 "source_rank":r.source_rank,"offered_rank":offered.iter().sum::<u64>(),"not_offered_rank":r.source_rank-offered.iter().sum::<u64>(),
 "delivered_rank":delivered.iter().sum::<u64>(),"pending_rank":pending.iter().flatten().map(|p|p.len()).sum::<u64>(),"live_rank":ds.iter().map(|d|d.occupied()).sum::<u64>(),
 "completed":arrival.iter().filter(|x|x.is_some()).count(),"arrival_tick16":arrival,"physical_arrival_tick16":r.physical.owners.iter().map(|o|o.done).collect::<Vec<_>>(),
 "matched_p95_abs_s":p95(&mut err),"signed_arrival_delta_s":signed,"unmatched_completion":unmatched,
 "max_enter_sup_per_out":norm(max_a),"max_exit_sup_per_out":norm(max_b),"max_occupancy_delta_m":max_occ.map(|x|x as f64/Q as f64)}),
    )
}
fn matrix(skip: bool) -> Res<Value> {
    let mut runs = vec![];
    let mut comparisons = vec![];
    let mut k04s = vec![];
    let mut pairs = vec![];
    for c in CASES {
        let mut partial = vec![];
        for d in [4, 8, 16] {
            let (w, _) = run(c, Policy::Whole, d, skip)?;
            let (p, _) = run(c, Policy::Partial, d, skip)?;
            pairs.push(json!({"case":c,"den":d,"whole_drain_s":w.drain_s,"partial_drain_s":p.drain_s,"whole_completed":w.completed,"partial_completed":p.completed,"partial_peak_out_live":p.physical.peak_out_live,"partial_leader_grants":p.physical.leader_grants}));
            runs.push(w);
            partial.push(p);
        }
        comparisons.push(compare(&partial[0], &partial[2]));
        comparisons.push(compare(&partial[1], &partial[2]));
        k04s.push(k04(&partial[2])?);
        runs.extend(partial);
    }
    Ok(
        json!({"schema":"akm4_footprint_matrix_v0","model_identity":ID,"status":"REFERENCE_ONLY","release_accepted":false,"original_v03":"BLOCKED_UNCHANGED",
 "rank_per_m":Q,"runs":runs,"pairs":pairs,"comparisons":comparisons,"k04_conditional":k04s}),
    )
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn bytes(s: &Sim) -> Res<Vec<u8>> {
    serde_json::to_vec(s).map_err(|e| e.to_string())
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    schema: String,
    sha256: String,
    sim: Sim,
}
fn encode(s: &Sim) -> Res<Vec<u8>> {
    serde_json::to_vec(&Checkpoint {
        schema: "akm4_footprint_checkpoint_v0".into(),
        sha256: hash(&bytes(s)?),
        sim: s.clone(),
    })
    .map_err(|e| e.to_string())
}
fn decode(b: &[u8]) -> Res<Sim> {
    need(b.len() <= 4 << 20, "checkpoint size")?;
    let c: Checkpoint = serde_json::from_slice(b).map_err(|e| e.to_string())?;
    need(
        c.schema == "akm4_footprint_checkpoint_v0" && hash(&bytes(&c.sim)?) == c.sha256,
        "checkpoint identity",
    )?;
    c.sim.state.validate()?;
    let mut s = Sim::new(c.sim.state.case, c.sim.state.policy, c.sim.state.den)?;
    s.advance(c.sim.state.tick, false)?;
    need(bytes(&s)? == bytes(&c.sim)?, "checkpoint prefix mismatch")?;
    Ok(c.sim)
}
fn value<T: Serialize>(v: T) -> Res<Value> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}
fn parse_den(s: &str) -> Res<u64> {
    s.parse().map_err(|_| "invalid denominator".into())
}
fn verify_parent(path: &Path) -> Res<Value> {
    let v: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let old = v["runs"].as_array().ok_or("old runs")?;
    need(old.len() == 18, "old count")?;
    let mut count = 0;
    let mut owner_count = 0;
    for c in CASES {
        for d in [4, 8, 16] {
            let r = value(run(c, Policy::Whole, d, true)?.0)?;
            let a = old
                .iter()
                .find(|a| a["case"] == c.name() && a["den"] == d)
                .ok_or("old case")?;
            for k in ["source", "completed", "censored", "drain_s"] {
                need(a[k] == r[k], &format!("parent {k} mismatch"))?;
            }
            let p = a["physical"]["owners"].as_array().ok_or("parent owners")?;
            let q = r["physical"]["owners"].as_array().ok_or("new owners")?;
            need(p.len() == q.len(), "owner shape")?;
            for (x, y) in p.iter().zip(q) {
                for k in [
                    "id", "lane", "out", "length", "u", "x", "v", "grant", "front", "clear", "done",
                ] {
                    need(
                        x[k] == y[k],
                        &format!("parent {} {d} {k} mismatch", c.name()),
                    )?;
                }
                owner_count += 1;
            }
            count += 1;
        }
    }
    Ok(
        json!({"parent_runs":count,"exact_owner_records":owner_count,"status":"MATCHED_SELECTED_PHYSICAL_FIELDS"}),
    )
}
fn bench() -> Res<Value> {
    use std::time::Instant;
    let mut rows = vec![];
    for rep in 0..3 {
        let mut results: [Option<Vec<Run>>; 2] = [None, None];
        let mut times = [0.; 2];
        let mut steps = [0u64; 2];
        for k in if rep % 2 == 0 { [0, 1] } else { [1, 0] } {
            let t = Instant::now();
            let mut runs = vec![];
            for c in CASES {
                for d in [4, 8, 16] {
                    let (r, n) = run(c, Policy::Partial, d, k == 1)?;
                    steps[k] += n;
                    runs.push(r);
                }
            }
            times[k] = t.elapsed().as_secs_f64();
            results[k] = Some(runs);
        }
        need(results[0] == results[1], "skip changed physics")?;
        let bytes = serde_json::to_vec(results[0].as_ref().unwrap()).map_err(|e| e.to_string())?;
        rows.push(json!({"rep":rep+1,"full_s":times[0],"skip_s":times[1],"full_steps":steps[0],"skip_steps":steps[1],"physical_sha256":hash(&bytes)}));
    }
    Ok(
        json!({"scope":"same partial model 18 fixed arms; simulation+receipt construction, no K04 replay or I/O", "pairs":rows}),
    )
}
pub fn command(a: &[String]) -> Res<Value> {
    match a{
 [c] if c=="matrix"=>matrix(true),
 [c] if c=="bench"=>bench(),
 [c,p] if c=="verify-parent"=>verify_parent(Path::new(p)),
 [c,case,p,den] if c=="run"=>value(run(Case::parse(case)?,Policy::parse(p)?,parse_den(den)?,true)?.0),
 [c,case,p,den,cut,path] if c=="checkpoint"=>{
 let d=parse_den(den)?;let mut s=Sim::new(Case::parse(case)?,Policy::parse(p)?,d)?;
 let t=cut.parse::<u64>().map_err(|_|"invalid cut".to_owned())?;need(t<=H,"cut beyond horizon")?;s.advance(t*d,false)?;
 let b=encode(&s)?;use std::io::Write;let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;f.write_all(&b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())?;
 Ok(json!({"tick":s.state.tick,"sha256":hash(&b),"bytes":b.len()}))}
 [c,path] if c=="resume"=>{
 need(fs::metadata(path).map_err(|e|e.to_string())?.len()<=4<<20,"checkpoint size")?;
 let mut s=decode(&fs::read(path).map_err(|e|e.to_string())?)?;s.advance(H*s.state.den,true)?;value(receipt(s)?)}
 _=>Err("usage: matrix | bench | verify-parent PATH | run CASE POLICY DEN | checkpoint CASE POLICY DEN CUT PATH | resume PATH".into())}
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_space_not_whole_link() {
        assert!(!can_receive(false, Some(26.), 40., 5., 4.));
        assert!(can_receive(true, Some(26.), 40., 5., 4.));
        assert!(!can_receive(true, Some(23.), 40., 5., 4.));
        assert!(can_receive(true, None, 40., 5., 4.));
    }
    #[test]
    fn partial_merge_drains_and_shares() {
        let (r, _) = run(Case::Merge, Policy::Partial, 16, true).unwrap();
        assert_eq!(r.completed, 8);
        assert!(r.physical.peak_out_live[0] > 1 && r.physical.leader_grants > 0);
        assert_eq!(r.exited_rank, r.source_rank);
        assert_eq!(r.live_rank, 0);
    }
    #[test]
    fn exact_dyadic_boundary() {
        assert_eq!(prefix(10., 10., 5.), 0);
        assert_eq!(prefix(15., 10., 5.), 5 * Q);
        assert_eq!(
            prefix(f64::from_bits(15f64.to_bits() - 1), 10., 5.),
            5 * Q - 1
        );
        assert_eq!(prefix(10.125, 10., 5.), Q / 8);
        assert_eq!(prefix(60.5, 60., 8.), Q / 2);
    }
    #[test]
    fn blocked_and_closed_partition() {
        for (c, n) in [(Case::Blocked, 1), (Case::Closed, 0)] {
            let (r, _) = run(c, Policy::Partial, 16, true).unwrap();
            assert_eq!(r.completed, n);
            assert_eq!(r.censored, 8 - n);
            assert_eq!(r.entered_rank - r.exited_rank, r.live_rank);
        }
    }
    #[test]
    fn checkpoint_and_exact_terminal_skip() {
        let mut s = Sim::new(Case::Mixed, Policy::Partial, 16).unwrap();
        s.advance(18 * 16, false).unwrap();
        let b = encode(&s).unwrap();
        let mut t = decode(&b).unwrap();
        t.advance(H * 16, true).unwrap();
        let (fresh, _) = run(Case::Mixed, Policy::Partial, 16, false).unwrap();
        assert_eq!(receipt(t).unwrap(), fresh);
        s.state.rr = 1 - s.state.rr;
        assert!(decode(&encode(&s).unwrap()).is_err());
    }
    #[test]
    fn actual_k04_offer_conservation() {
        let (r, _) = run(Case::Mixed, Policy::Partial, 16, true).unwrap();
        let v = k04(&r).unwrap();
        assert_eq!(v["offered_rank"], r.entered_rank);
        assert_eq!(v["delivered_rank"], r.source_rank);
        assert_eq!(v["completed"], r.source);
    }
    #[test]
    fn input_rejects() {
        assert!(Sim::new(Case::Merge, Policy::Partial, 0).is_err());
        assert!(Policy::parse("bad").is_err());
    }
    #[test]
    fn malformed_resealed_length_rejected_before_rank_arithmetic() {
        let mut s = Sim::new(Case::Mixed, Policy::Partial, 16).unwrap();
        s.advance(32, false).unwrap();
        s.state.owners[0].length = f64::MAX;
        assert!(decode(&encode(&s).unwrap()).is_err());
    }
}

pub mod midpoint;
