//! Existing E1 numerical repair of Cycle03's ordered footprint law.
use super::*;
mod affine;
mod conditional;
mod conditional_kernel;
mod marked_partition;
mod strict;
mod strict_kernel;
use rayon::prelude::*;
const MICRO: u64 = 1 << 24;
const ID1: &str = "akm4-footprint-midpoint-event-v0";
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Method {
    Grid,
    Event,
    Rk4,
}
impl Method {
    fn parse(s: &str) -> Res<Self> {
        match s {
            "grid" => Ok(Self::Grid),
            "event" => Ok(Self::Event),
            "rk4" => Ok(Self::Rk4),
            _ => Err("method".into()),
        }
    }
}
fn middle(v: f64, u: f64, gap: Option<(f64, f64)>, dt: f64) -> f64 {
    let z = 1. + dt / 2.;
    let yu = (v + dt * u / 2.) / z;
    let y = if let Some((h, dr)) = gap {
        let y0 = v / z;
        let yg = (v + dt * (h + dr / 2.) / 8.) / (z + dt * dt / 16.);
        yg.clamp(y0, yu)
    } else {
        yu
    };
    y.min(v + dt)
}
fn target(y: f64, u: f64, gap: Option<(f64, f64)>, dt: f64) -> f64 {
    let w = gap.map_or(u, |(h, dr)| ((h + dr / 2. - dt * y / 2.) / 4.).clamp(0., u));
    (w - y).clamp(-4., 2.)
}
fn scalar_root(v: f64, u: f64, gap: Option<(f64, f64)>, dt: f64) -> f64 {
    // Independent monotone residual solve, not the piecewise rational formula.
    let mut lo = v / 2.;
    let mut hi = (v + u) / 2.;
    for _ in 0..54 {
        let m = (lo + hi) / 2.;
        if m - v - dt * target(m, u, gap, dt) / 2. > 0. {
            hi = m
        } else {
            lo = m
        }
    }
    (lo + hi) / 2.
}
type Xv = [f64; 2];
type Points = [Xv; 8];
fn partition_totals(xs: &[(f64, f64)], out: usize) -> [u64; 5] {
    let mut totals = [0; 5];
    for &(x, l) in xs {
        for (k, r) in totals.iter_mut().enumerate() {
            let b = J + (SINK[out] - J) * k as f64 / 4.;
            *r += prefix(x, b, l);
        }
    }
    totals
}
fn avx2_available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}
fn add_stage(x: &Points, k: &Points, h: f64, simd: bool) -> Points {
    #[cfg(target_arch = "x86_64")]
    if simd {
        // SAFETY: caller selects SIMD only after runtime detection; arrays
        // contain 16 contiguous initialized f64 and do not overlap output.
        return unsafe { add_stage_avx2(x, k, h) };
    }
    let _ = simd;
    std::array::from_fn(|i| std::array::from_fn(|j| x[i][j] + h * k[i][j]))
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn add_stage_avx2(x: &Points, k: &Points, h: f64) -> Points {
    use std::arch::x86_64::*;
    let mut out = [[0.; 2]; 8];
    let xp = x.as_ptr().cast::<f64>();
    let kp = k.as_ptr().cast::<f64>();
    let op = out.as_mut_ptr().cast::<f64>();
    let h = _mm256_set1_pd(h);
    for j in (0..16).step_by(4) {
        // No fused multiply-add; preserve two original rounding barriers.
        let y = _mm256_add_pd(
            _mm256_loadu_pd(xp.add(j)),
            _mm256_mul_pd(h, _mm256_loadu_pd(kp.add(j))),
        );
        _mm256_storeu_pd(op.add(j), y);
    }
    out
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Work1 {
    steps: u64,
    trials: u64,
    localized: u64,
    brackets: u64,
    scalar_checks: u64,
    max_scalar_error: f64,
    max_residual: f64,
    min_cone_m: f64,
    min_v: f64,
    max_speed_excess: f64,
    spatial_checks: u64,
    peak_rank: [u64; 2],
    leader_grants: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct ESim {
    case: Case,
    method: Method,
    den: u64,
    t: u64,
    rr: usize,
    owners: Vec<Owner>,
    order: [Vec<usize>; 2],
    live: [VecDeque<Span>; 2],
    curve: Vec<[u64; 5]>,
    common: Vec<[u64; 4]>,
    work: Work1,
    simd: bool,
}
impl ESim {
    fn new(case: Case, method: Method, den: u64, simd: bool) -> Res<Self> {
        need(
            match method {
                Method::Grid => [4, 8, 16].contains(&den),
                Method::Event => [4, 8, 16, 64].contains(&den),
                Method::Rk4 => den == 256,
            },
            "registered method/grid",
        )?;
        let s = State::new(case, Policy::Partial, 16)?;
        need(s.owners.len() <= 8, "registered stack domain")?;
        Ok(Self {
            case,
            method,
            den,
            t: 0,
            rr: 0,
            owners: s.owners,
            order: [vec![], vec![]],
            live: [VecDeque::new(), VecDeque::new()],
            curve: vec![[0; 5]],
            common: vec![[0; 4]],
            work: Work1::default(),
            simd: simd && avx2_available(),
        })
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
    fn token_free(&self) -> bool {
        !self
            .owners
            .iter()
            .any(|o| o.grant.is_some() && o.clear.is_none())
    }
    fn grant(&mut self) -> Res<()> {
        if !self.token_free() {
            return Ok(());
        }
        let chosen = [self.rr, 1 - self.rr]
            .into_iter()
            .filter_map(|l| self.head(l))
            .find(|&i| {
                let o = &self.owners[i];
                let r = self
                    .tail(o.out)
                    .map(|p| self.owners[p].x - self.owners[p].length);
                self.case.allows(o.lane, o.out, self.t, MICRO)
                    && can_receive(true, r, SINK[o.out], o.length, o.u)
            });
        if let Some(i) = chosen {
            let j = self.owners[i].out;
            let p = self.tail(j);
            let r = p.map(|p| self.owners[p].x - self.owners[p].length);
            let o = &mut self.owners[i];
            need(o.x + 2. * o.v <= 1e-9, "grant ghost cone")?;
            if let Some(r) = r {
                need(r - o.x - 2. * o.v >= -1e-9, "grant actual cone")?;
                self.work.leader_grants += 1;
            }
            o.grant = Some(Grant {
                tick: self.t,
                x: o.x,
                v: o.v,
            });
            o.leader = p;
            o.grant_tail_rear = r;
            self.rr = 1 - o.lane;
            self.order[j].push(i);
        }
        Ok(())
    }
    fn points(&self) -> Points {
        std::array::from_fn(|i| self.owners.get(i).map_or([0.; 2], |o| [o.x, o.v]))
    }
    fn obstacle(&self, i: usize, p: &[Xv]) -> Option<f64> {
        let o = &self.owners[i];
        if o.grant.is_some() {
            o.leader
                .filter(|&j| self.owners[j].done.is_none())
                .map(|j| p[j][0] - self.owners[j].length)
        } else if i % 4 == 0 {
            Some(0.)
        } else {
            Some(0f64.min(p[i - 1][0] - self.owners[i - 1].length))
        }
    }
    fn motion_order(&self) -> [usize; 8] {
        let mut ids = std::array::from_fn(|i| i);
        ids[..self.owners.len()].sort_unstable_by_key(|&i| {
            self.owners[i]
                .grant
                .as_ref()
                .map_or((1, 0, i), |g| (0, g.tick, i))
        });
        ids
    }
    fn midpoint_trial(&self, dt: f64) -> Points {
        let old = self.points();
        let mut new = old;
        for &i in &self.motion_order()[..self.owners.len()] {
            let o = &self.owners[i];
            if o.done.is_some() {
                continue;
            }
            let gap = self
                .obstacle(i, &old)
                .zip(self.obstacle(i, &new))
                .map(|(a, b)| (a - o.x, b - a));
            let y = middle(o.v, o.u, gap, dt);
            let v1 = (2. * y - o.v).clamp(0., o.u);
            new[i] = [o.x + dt * (o.v + v1) / 2., v1];
        }
        new
    }
    fn derivative(&self, p: &Points) -> Points {
        std::array::from_fn(|i| {
            let Some(o) = self.owners.get(i) else {
                return [0.; 2];
            };
            if o.done.is_some() {
                return [0.; 2];
            }
            let [x, v] = p[i];
            let w = self
                .obstacle(i, p)
                .map_or(o.u, |r| ((r - x) / 4.).clamp(0., o.u));
            [v, (w - v).clamp(-4., 2.)]
        })
    }
    fn rk4_trial(&self, dt: f64) -> Points {
        let x = self.points();
        let k1 = self.derivative(&x);
        let k2 = self.derivative(&add_stage(&x, &k1, dt / 2., self.simd));
        let k3 = self.derivative(&add_stage(&x, &k2, dt / 2., self.simd));
        let k4 = self.derivative(&add_stage(&x, &k3, dt, self.simd));
        std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                x[i][j] + dt * (k1[i][j] + 2. * k2[i][j] + 2. * k3[i][j] + k4[i][j]) / 6.
            })
        })
    }
    fn trial(&mut self, t: u64) -> Points {
        self.work.trials += 1;
        let dt = t as f64 / MICRO as f64;
        if self.method == Method::Rk4 {
            self.rk4_trial(dt)
        } else {
            self.midpoint_trial(dt)
        }
    }
    fn event(&self, p: &[Xv]) -> bool {
        if self.owners.iter().enumerate().any(|(i, o)| {
            o.grant.is_some()
                && o.done.is_none()
                && (o.front.is_none() && p[i][0] > 0.
                    || o.clear.is_none() && p[i][0] - o.length >= J
                    || p[i][0] - o.length >= SINK[o.out])
        }) {
            return true;
        }
        if !self.token_free() {
            return false;
        }
        [self.rr, 1 - self.rr]
            .into_iter()
            .filter_map(|l| self.head(l))
            .any(|i| {
                let o = &self.owners[i];
                self.case.allows(o.lane, o.out, self.t, MICRO)
                    && self.tail(o.out).is_some_and(|j| {
                        let l = &self.owners[j];
                        let old = l.x - l.length;
                        let new = p[j][0] - l.length;
                        !can_receive(true, Some(old), SINK[o.out], o.length, o.u)
                            && can_receive(true, Some(new), SINK[o.out], o.length, o.u)
                    })
            })
    }
    fn rank_totals(&self) -> [u64; 4] {
        let mut s = [0; 4];
        for o in &self.owners {
            s[o.out] += o.a;
            s[2 + o.out] += o.b;
        }
        s
    }
    fn validate(&mut self) -> Res<()> {
        let p = self.points();
        let mut token = 0;
        for (i, o) in self.owners.iter().enumerate() {
            need(
                o.x.is_finite() && o.v.is_finite() && o.v >= -1e-10 && o.v <= o.u + 1e-10,
                "velocity cone",
            )?;
            self.work.min_v = self.work.min_v.min(o.v);
            self.work.max_speed_excess = self.work.max_speed_excess.max(o.v - o.u);
            if o.done.is_none() {
                if let Some(r) = self.obstacle(i, &p) {
                    let h = r - o.x - 2. * o.v;
                    self.work.min_cone_m = self.work.min_cone_m.min(h);
                    need(h >= -1e-9, "actual leader cone")?;
                }
            }
            need(
                o.b <= o.a
                    && o.a <= o.total()
                    && o.a == prefix(o.x, J, o.length)
                    && o.b == prefix(o.x, SINK[o.out], o.length),
                "owner rank",
            )?;
            if let Some(g) = &o.grant {
                need(
                    g.tick <= self.t && self.case.allows(o.lane, o.out, g.tick, MICRO),
                    "grant clock",
                )?;
                if i % 4 != 0 {
                    need(
                        self.owners[i - 1].clear.is_some_and(|t| t <= g.tick),
                        "lane fifo",
                    )?;
                }
                need(
                    o.front.is_some() == (o.x > 0.)
                        && o.clear.is_some() == (o.x - o.length >= J)
                        && o.done.is_some() == (o.b == o.total()),
                    "passage stamp",
                )?;
                if let Some(t) = o.front {
                    need(g.tick < t && t <= self.t, "front order")?;
                }
                if let Some(t) = o.clear {
                    need(
                        o.front.is_some_and(|x| x <= t) && t <= self.t,
                        "clear order",
                    )?;
                }
                if let Some(t) = o.done {
                    need(o.clear.is_some_and(|x| x <= t) && t <= self.t, "done order")?;
                }
                if o.clear.is_none() {
                    token += 1
                }
            } else {
                need(
                    o.a == 0
                        && o.b == 0
                        && o.leader.is_none()
                        && o.front.is_none()
                        && o.clear.is_none()
                        && o.done.is_none(),
                    "waiting source",
                )?;
            }
        }
        need(token <= 1, "conflict token")?;
        for j in 0..2 {
            let mut qa = false;
            let mut qb = false;
            let mut prev = None;
            let mut live = self.live[j].iter();
            let mut occ = 0;
            for &i in &self.order[j] {
                let o = &self.owners[i];
                need(o.out == j && o.grant.is_some(), "grant order")?;
                if let Some(k) = prev {
                    need(
                        self.owners[k as usize].grant.as_ref().unwrap().tick
                            < o.grant.as_ref().unwrap().tick,
                        "grant sequence",
                    )?;
                }
                if let Some(k) = o.leader {
                    need(Some(k) == prev, "actual predecessor identity")?;
                }
                prev = Some(i);
                need(
                    (!qa || o.a == 0) && (!qb || o.b == 0),
                    "ordered footprint prefix",
                )?;
                qa |= o.a < o.total();
                qb |= o.b < o.total();
                occ += o.a - o.b;
                if o.b < o.a {
                    need(
                        live.next()
                            == Some(&Span {
                                owner: i,
                                lo: o.b,
                                hi: o.a,
                            }),
                        "live span order",
                    )?;
                }
            }
            need(
                live.next().is_none() && occ <= (SINK[j] - J) as u64 * Q,
                "live rank capacity",
            )?;
            self.work.peak_rank[j] = self.work.peak_rank[j].max(occ);
            // Identical dyadic boundaries; reuse exact integer prefix totals.
            let mut xs = [(0., 0.); 8];
            for (k, &i) in self.order[j].iter().enumerate() {
                let o = &self.owners[i];
                xs[k] = (o.x, o.length);
            }
            let sums = partition_totals(&xs[..self.order[j].len()], j);
            for n in [1, 2, 4] {
                let mut total = 0;
                for k in 0..n {
                    let a = J + (SINK[j] - J) * k as f64 / n as f64;
                    let b = J + (SINK[j] - J) * (k + 1) as f64 / n as f64;
                    let part = sums[k * 4 / n] - sums[(k + 1) * 4 / n];
                    need(part <= ((b - a) * Q as f64) as u64, "partition capacity")?;
                    total += part;
                }
                need(total == occ, "partition telescoping")?;
                self.work.spatial_checks += 1;
            }
        }
        Ok(())
    }
    fn commit(&mut self, dtick: u64, new: Points, audit: bool) -> Res<()> {
        self.commit_with(dtick, new, audit, |s, ranks, _old| {
            for j in 0..2 {
                for &i in &s.order[j] {
                    let o = &s.owners[i];
                    let n = o.b - ranks[i].1;
                    if n > 0 {
                        let p = take(&mut s.live[j], n)?;
                        need(
                            p == Span {
                                owner: i,
                                lo: ranks[i].1,
                                hi: o.b,
                            },
                            "actual span exit",
                        )?;
                    }
                }
                for &i in &s.order[j] {
                    let o = &s.owners[i];
                    if o.a > ranks[i].0 {
                        append(
                            &mut s.live[j],
                            Span {
                                owner: i,
                                lo: ranks[i].0,
                                hi: o.a,
                            },
                            Representation::Compact,
                        )?;
                    }
                }
            }
            Ok(())
        })
    }
    fn commit_with<F>(&mut self, dtick: u64, new: Points, audit: bool, consumer: F) -> Res<()>
    where
        F: FnOnce(&mut Self, &[(u64, u64); 8], &Points) -> Res<()>,
    {
        let old = self.points();
        let dt = dtick as f64 / MICRO as f64;
        if audit && self.method != Method::Rk4 {
            for (i, o) in self.owners.iter().enumerate() {
                if o.done.is_some() {
                    continue;
                }
                let gap = self
                    .obstacle(i, &old)
                    .zip(self.obstacle(i, &new))
                    .map(|(a, b)| (a - o.x, b - a));
                let y = (o.v + new[i][1]) / 2.;
                let q = scalar_root(o.v, o.u, gap, dt);
                let err = (y - q).abs();
                let res = (y - o.v - dt * target(y, o.u, gap, dt) / 2.).abs();
                self.work.max_scalar_error = self.work.max_scalar_error.max(err);
                self.work.max_residual = self.work.max_residual.max(res);
                self.work.scalar_checks += 1;
                need(
                    err <= 2e-12 && res <= 2e-12,
                    "independent midpoint root mismatch",
                )?;
            }
        }
        let ranks: [(u64, u64); 8] =
            std::array::from_fn(|i| self.owners.get(i).map_or((0, 0), |o| (o.a, o.b)));
        self.t += dtick;
        self.work.steps += 1;
        for (i, o) in self.owners.iter_mut().enumerate() {
            if o.done.is_some() {
                continue;
            }
            need(
                new[i][0] >= o.x - 1e-12 && new[i][0] - o.x <= dt * o.u + 1e-10,
                "nonmonotone motion/bound",
            )?;
            [o.x, o.v] = new[i];
            if o.grant.is_some() {
                if o.front.is_none() && o.x > 0. {
                    o.front = Some(self.t);
                }
                if o.clear.is_none() && o.x - o.length >= J {
                    o.clear = Some(self.t);
                }
                if o.done.is_none() && o.x - o.length >= SINK[o.out] {
                    o.done = Some(self.t);
                }
            }
            o.a = prefix(o.x, J, o.length);
            o.b = prefix(o.x, SINK[o.out], o.length);
            need(
                o.a >= ranks[i].0 && o.b >= ranks[i].1 && o.b <= ranks[i].0,
                "rank monotonic/relay",
            )?;
        }
        consumer(self, &ranks, &old)?;
        self.validate()?;
        let [a, b, c, d] = self.rank_totals();
        if self.curve.last().unwrap()[1..] != [a, b, c, d] {
            self.curve.push([self.t, a, b, c, d]);
        }
        if self.t % (MICRO / 4) == 0 {
            self.common.push([a, b, c, d]);
        }
        Ok(())
    }
    fn advance(&mut self, end: u64, audit: bool) -> Res<()> {
        need(
            end <= H * MICRO && end >= self.t && end % (MICRO / 4) == 0,
            "horizon",
        )?;
        let macrostep = MICRO / self.den;
        while self.t < end {
            if self.owners.iter().all(|o| o.done.is_some()) {
                let val = self.rank_totals();
                for _ in (self.t / (MICRO / 4) + 1)..=(end / (MICRO / 4)) {
                    self.common.push(val);
                }
                self.t = end;
                break;
            }
            self.grant()?;
            let mut dt = ((self.t / macrostep + 1) * macrostep).min(end) - self.t;
            let mut p = self.trial(dt);
            if self.method != Method::Grid && self.event(&p) {
                let mut lo = 0;
                let mut hi = dt;
                while hi - lo > 1 {
                    let mid = (lo + hi) / 2;
                    let z = self.trial(mid);
                    if self.event(&z) {
                        hi = mid;
                        p = z
                    } else {
                        lo = mid
                    }
                }
                if hi != dt {
                    dt = hi;
                    p = self.trial(dt);
                }
                let l = if dt == 1 {
                    self.points()
                } else {
                    self.trial(dt - 1)
                };
                need(!self.event(&l) && self.event(&p), "event bracket")?;
                self.work.localized += 1;
                self.work.brackets += 1;
            }
            self.commit(dt, p, audit)?;
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize)]
struct Receipt1 {
    case: Case,
    method: String,
    den: u64,
    source: usize,
    source_rank: u64,
    completed: usize,
    drain_s: Option<f64>,
    owners: Vec<Owner>,
    rank_curve: Vec<[u64; 5]>,
    common_rank: Vec<[u64; 4]>,
    work: Value,
}
fn one(c: Case, m: Method, d: u64, audit: bool) -> Res<Receipt1> {
    one_mode(c, m, d, audit, true)
}
fn one_mode(c: Case, m: Method, d: u64, audit: bool, simd: bool) -> Res<Receipt1> {
    let mut s = ESim::new(c, m, d, simd)?;
    s.advance(H * MICRO, audit)?;
    need(s.common.len() == H as usize * 4 + 1, "common grid coverage")?;
    let source = s.owners.len();
    let completed = s.owners.iter().filter(|o| o.done.is_some()).count();
    let expect = match c {
        Case::Blocked => 1,
        Case::Closed => 0,
        _ => source,
    };
    need(completed == expect, "scoped drain or blocked count")?;
    let r = s.rank_totals();
    let total = s.owners.iter().map(Owner::total).sum::<u64>();
    need(
        r[2] + r[3] <= r[0] + r[1] && r[0] + r[1] <= total,
        "terminal source partition",
    )?;
    let drain_s = if completed == source {
        s.owners
            .iter()
            .filter_map(|o| o.done)
            .max()
            .map(|t| t as f64 / MICRO as f64)
    } else {
        None
    };
    Ok(Receipt1 {
        case: c,
        method: format!("{m:?}").to_lowercase(),
        den: d,
        source,
        source_rank: total,
        completed,
        drain_s,
        owners: s.owners,
        rank_curve: s.curve,
        common_rank: s.common,
        work: value(s.work)?,
    })
}
fn euler(c: Case, d: u64) -> Res<Receipt1> {
    let (r, n) = run(c, Policy::Partial, d, true)?;
    let mut owners = r.physical.owners;
    for o in &mut owners {
        for t in [&mut o.front, &mut o.clear, &mut o.done] {
            if let Some(v) = t {
                *v = *v * MICRO / d;
            }
        }
        if let Some(g) = &mut o.grant {
            g.tick = g.tick * MICRO / d;
        }
    }
    let mut curve = vec![[0; 5]];
    let mut totals = [0; 4];
    let mut k = 0;
    for e in &r.events {
        let t = e.tick * MICRO / d;
        if t != k && k != 0 {
            curve.push([k, totals[0], totals[1], totals[2], totals[3]]);
        }
        totals[e.out] += e.enter;
        totals[2 + e.out] += e.leave;
        k = t;
    }
    if k != 0 {
        curve.push([k, totals[0], totals[1], totals[2], totals[3]]);
    }
    let mut j = 0;
    let mut common = vec![];
    for t in 0..=H * 4 {
        while j + 1 < curve.len() && curve[j + 1][0] <= t * MICRO / 4 {
            j += 1;
        }
        common.push(curve[j][1..].try_into().unwrap());
    }
    Ok(Receipt1 {
        case: c,
        method: "euler".into(),
        den: d,
        source: r.source,
        source_rank: r.source_rank,
        completed: r.completed,
        drain_s: r.drain_s,
        owners,
        rank_curve: curve,
        common_rank: common,
        work: json!({"steps":n}),
    })
}
fn diff_rank(a: [u64; 4], b: [u64; 4]) -> [u64; 2] {
    [
        (a[0] + a[1]).abs_diff(b[0] + b[1]),
        (a[2] + a[3]).abs_diff(b[2] + b[3]),
    ]
}
fn raw_flux(a: &Receipt1, b: &Receipt1) -> [u64; 2] {
    let mut i = 0;
    let mut j = 0;
    let mut x = [0; 4];
    let mut y = [0; 4];
    let mut out = [0; 2];
    while i < a.rank_curve.len() || j < b.rank_curve.len() {
        let t = a
            .rank_curve
            .get(i)
            .map_or(u64::MAX, |r| r[0])
            .min(b.rank_curve.get(j).map_or(u64::MAX, |r| r[0]));
        if a.rank_curve.get(i).is_some_and(|r| r[0] == t) {
            x = a.rank_curve[i][1..].try_into().unwrap();
            i += 1;
        }
        if b.rank_curve.get(j).is_some_and(|r| r[0] == t) {
            y = b.rank_curve[j][1..].try_into().unwrap();
            j += 1;
        }
        let z = diff_rank(x, y);
        for k in 0..2 {
            out[k] = out[k].max(z[k]);
        }
    }
    out
}
fn cdf_count(a: &Receipt1, b: &Receipt1, k: usize) -> u64 {
    let x = a
        .owners
        .iter()
        .filter_map(|o| stamp(o, k))
        .collect::<Vec<_>>();
    let y = b
        .owners
        .iter()
        .filter_map(|o| stamp(o, k))
        .collect::<Vec<_>>();
    x.iter()
        .chain(&y)
        .map(|&t| {
            x.iter()
                .filter(|&&v| v <= t)
                .count()
                .abs_diff(y.iter().filter(|&&v| v <= t).count()) as u64
        })
        .max()
        .unwrap_or(0)
}
fn quant(v: &mut [f64]) -> Option<f64> {
    if v.is_empty() {
        None
    } else {
        v.sort_by(f64::total_cmp);
        Some(v[(95 * v.len()).div_ceil(100) - 1])
    }
}
fn compare1(a: &Receipt1, b: &Receipt1) -> Value {
    let c = (0..3)
        .map(|k| cdf_count(a, b, k) as f64 / a.source as f64)
        .collect::<Vec<_>>();
    let raw = raw_flux(a, b).map(|q| q as f64 / a.source_rank as f64);
    let mut sample = [0u64; 2];
    for (x, y) in a.common_rank.iter().zip(&b.common_rank) {
        let z = diff_rank(*x, *y);
        for k in 0..2 {
            sample[k] = sample[k].max(z[k]);
        }
    }
    let sample = sample.map(|q| q as f64 / a.source_rank as f64);
    let mut err = vec![];
    let mut refs = vec![];
    let mut x = vec![];
    let mut y = vec![];
    let mut unmatched = 0;
    for (p, q) in a.owners.iter().zip(&b.owners) {
        match (p.done, q.done) {
            (Some(t), Some(s)) => {
                err.push(t.abs_diff(s) as f64 / MICRO as f64);
                refs.push(s as f64 / MICRO as f64);
            }
            (None, None) => {}
            _ => unmatched += 1,
        }
        x.push(p.done.unwrap_or(H * MICRO));
        y.push(q.done.unwrap_or(H * MICRO));
    }
    x.sort_unstable();
    y.sort_unstable();
    let w1 = x.iter().zip(&y).map(|(x, y)| x.abs_diff(*y)).sum::<u64>() as f64
        / (MICRO as f64 * a.source as f64);
    let p = quant(&mut err);
    let lim = quant(&mut refs).map(|v| (v * 0.01).max(1.));
    json!({"case":a.case,"method":a.method,"den":a.den,"reference_method":b.method,"reference_den":b.den,
 "cdf_sup_front_clear_sink":c,"cdf_pass":c[2]<=0.001,"raw_rank_flux_sup":raw,"raw_rank_flux_pass":raw.iter().all(|&v|v<=0.001),
 "common_quarter_rank_flux_sup":sample,"common_quarter_rank_flux_pass":sample.iter().all(|&v|v<=0.001),
 "matched_p95_s":p,"p95_limit_s":lim,"p95_pass":p.zip(lim).map(|(p,l)|p<=l),"unmatched":unmatched,"capped_w1_s":w1})
}
fn analytic() -> Value {
    let mut a = vec![];
    for d in [4, 8, 16, 64] {
        for t in [1, 2, 4] {
            let dt = 1. / d as f64;
            let (mut x, mut v) = (0., 2.);
            let (mut h, mut w) = (4., 1.);
            for _ in 0..t * d {
                let y = middle(v, 4., None, dt);
                x += dt * y;
                v = 2. * y - v;
                let z = middle(w, 4., Some((h, 0.)), dt);
                h -= dt * z;
                w = 2. * z - w;
            }
            let f = t as f64;
            let exp = (-f).exp();
            let e = (-f / 2.).exp();
            a.push(json!({"den":d,"t_s":t,"free_x_error_m":(x-(4.*f-2.*(1.-exp))).abs(),"free_v_error_mps":(v-(4.-2.*exp)).abs(),
  "stationary_h_error_m":(h-(4.+f)*e).abs(),"stationary_v_error_mps":(w-(1.+f/2.)*e).abs()}));
        }
    }
    json!(a)
}
type CaseResult = (Vec<Receipt1>, Vec<Value>, Vec<Value>);
fn matrix_case(c: Case, simd: bool) -> Res<CaseResult> {
    let mut runs = vec![];
    let mut comps = vec![];
    let mut refines = vec![];
    let reference = one_mode(c, Method::Rk4, 256, false, simd)?;
    let mut es = vec![];
    for d in [4, 8, 16] {
        let e = euler(c, d)?;
        comps.push(compare1(&e, &reference));
        let g = one_mode(c, Method::Grid, d, true, simd)?;
        comps.push(compare1(&g, &reference));
        runs.push(g);
        let r = one_mode(c, Method::Event, d, true, simd)?;
        comps.push(compare1(&r, &reference));
        es.push(r);
    }
    let fine = one_mode(c, Method::Event, 64, true, simd)?;
    comps.push(compare1(&fine, &reference));
    refines.push(compare1(&es[0], &es[2]));
    refines.push(compare1(&es[1], &es[2]));
    runs.extend(es);
    runs.push(fine);
    runs.push(reference);
    Ok((runs, comps, refines))
}
fn matrix1(threads: usize, simd: bool) -> Res<Value> {
    need([1, 2, 4].contains(&threads), "matrix threads 1/2/4")?;
    let groups = if threads == 1 {
        CASES
            .iter()
            .map(|&c| matrix_case(c, simd))
            .collect::<Vec<_>>()
    } else {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| e.to_string())?
            .install(|| {
                CASES
                    .par_iter()
                    .map(|&c| matrix_case(c, simd))
                    .collect::<Vec<_>>()
            })
    };
    let mut runs = vec![];
    let mut comps = vec![];
    let mut refines = vec![];
    for g in groups {
        let (r, c, f) = g?;
        runs.extend(r);
        comps.extend(c);
        refines.extend(f);
    }
    Ok(
        json!({"schema":ID1,"microticks_per_s":MICRO,"scope":"same ordered finite footprint law; midpoint endpoint safety and explicit event refinement, not compressed closure","runs":runs,"comparison_to_ordered_rk4":comps,"adjacent_event_refinements":refines,"analytic":analytic(),"release_accepted":false}),
    )
}
fn bench1() -> Res<Value> {
    let mut out = vec![];
    for rep in 0..3 {
        let mut t = [0.; 3];
        let mut r: Vec<Option<Receipt1>> = vec![None, None, None];
        for k in if rep % 2 == 0 { [0, 1, 2] } else { [2, 1, 0] } {
            let start = std::time::Instant::now();
            let v = match k {
                0 => euler(Case::Mixed, 16)?,
                1 => one(Case::Mixed, Method::Event, 16, false)?,
                _ => one(Case::Mixed, Method::Event, 64, false)?,
            };
            t[k] = start.elapsed().as_secs_f64();
            r[k] = Some(v);
        }
        out.push(json!({"rep":rep+1,"wall_s":t,"euler16_vs_event64":compare1(r[0].as_ref().unwrap(),r[2].as_ref().unwrap()),"event16_vs_event64":compare1(r[1].as_ref().unwrap(),r[2].as_ref().unwrap())}));
    }
    Ok(
        json!({"scope":"single process mixed case repeated alternating, receipt construction included, no scalar audit in midpoint timing; not same achieved strict CDF error", "pairs":out}),
    )
}
pub fn command(a: &[String]) -> Res<Value> {
    match a {
        [m,t] if m == "balanced-localized-ring-matrix" => marked_partition::localized_ring_matrix(t.parse().map_err(|_| "threads")?),
        [m,mode] if m == "balanced-ring-standalone" => marked_partition::balanced_standalone(mode),
        [m,t] if m == "balanced-quotient-matrix" => marked_partition::balanced_matrix(t.parse().map_err(|_| "threads")?),
        [m,t] if m == "marked-partition-fine-candidate" => marked_partition::fine_candidate(t.parse().map_err(|_| "threads")?),
        [m,t] if m == "marked-partition-fine-reference" => marked_partition::fine_reference(t.parse().map_err(|_| "threads")?),
        [m,t] if m == "marked-partition-matrix" => marked_partition::matrix(t.parse().map_err(|_| "threads")?),
        [m] if m == "affine-refine-probe" => affine::refine_probe(),
        [m,t,b] if m == "affine-refine-matrix" => affine::refine_matrix(t.parse().map_err(|_| "threads")?, b.parse().map_err(|_| "depth")?),
        [m,t] if m == "affine-matrix" => affine::matrix(t.parse().map_err(|_| "threads")?),
        [m,t] if m == "strict-matrix" => strict::matrix(t.parse().map_err(|_| "threads")?),
        [m] if m == "strict-analytic" => strict::analytic(),
        [m,t] if m == "conditional-matrix" => conditional::matrix(t.parse().map_err(|_| "threads")?),
        [m] if m == "conditional-k03-exact" => conditional::k03_exact(),
        [m] if m == "matrix" => matrix1(1,true),
        [m] if m == "matrix-scalar" => matrix1(1,false),
        [m,t] if m=="matrix-parallel" => matrix1(t.parse().map_err(|_|"threads")?,true),
        [m] if m=="capabilities" => Ok(json!({"avx2":avx2_available(),"stack_owners":8,"parallel_threads":[1,2,4],"fma":false})),
        [m] if m == "bench" => bench1(),
        [m] if m == "analytic" => Ok(analytic()),
        [m, c, method, d] if m == "run" => value(one(
            Case::parse(c)?,
            Method::parse(method)?,
            parse_den(d)?,
            true,
        )?),
        _ => Err("usage balanced-localized-ring-matrix WORKERS | balanced-ring-standalone compact|expanded | balanced-quotient-matrix WORKERS | marked-partition-fine-candidate WORKERS | marked-partition-fine-reference WORKERS | marked-partition-matrix WORKERS | affine-refine-probe | affine-refine-matrix THREADS DEPTH | affine-matrix THREADS | strict-matrix THREADS | strict-analytic | conditional-matrix THREADS | conditional-k03-exact | matrix | matrix-scalar | matrix-parallel THREADS | capabilities | bench | analytic | run CASE grid|event|rk4 DEN".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn five_boundaries_preserve_old_partitions() {
        let xs = [(18., 5.), (13., 4.)];
        for j in 0..2 {
            let q = partition_totals(&xs, j);
            for n in [1, 2, 4] {
                for k in 0..n {
                    let a = J + (SINK[j] - J) * k as f64 / n as f64;
                    let b = J + (SINK[j] - J) * (k + 1) as f64 / n as f64;
                    let old = xs
                        .iter()
                        .map(|&(x, l)| prefix(x, a, l) - prefix(x, b, l))
                        .sum::<u64>();
                    assert_eq!(q[k * 4 / n] - q[(k + 1) * 4 / n], old);
                }
            }
        }
    }
    #[test]
    fn vector_stage_preserves_scalar_bits() {
        let x = std::array::from_fn(|i| [i as f64 * 0.1, -(i as f64) * 0.37]);
        let k = std::array::from_fn(|i| [(i as f64 + 1.) * 0.14, i as f64 / 17.]);
        for h in [0., 0.25, 1. / 256., 2f64.powi(-24)] {
            let a = add_stage(&x, &k, h, false);
            let b = add_stage(&x, &k, h, avx2_available());
            assert_eq!(
                a.map(|r| r.map(f64::to_bits)),
                b.map(|r| r.map(f64::to_bits))
            );
        }
    }
    #[test]
    fn midpoint_uses_coupled_gap() {
        let y = middle(1., 4., Some((2., 0.)), 0.25);
        assert!(
            (y - ((1. + 0.25 * 2. / 8.) / (1. + 0.25 / 2. + 0.25_f64.powi(2) / 16.))).abs() < 1e-14
        );
    }
    #[test]
    fn safe_event_merge_and_censoring() {
        let r = one(Case::Merge, Method::Event, 4, true).unwrap();
        assert_eq!(r.completed, 8);
        assert!(r.work["localized"].as_u64().unwrap() > 0);
        assert!(r.work["scalar_checks"].as_u64().unwrap() > 0);
        let b = one(Case::Blocked, Method::Event, 4, true).unwrap();
        assert_eq!(b.completed, 1);
    }
    #[test]
    fn free_and_stationary_second_order() {
        let a = analytic();
        let r = a.as_array().unwrap();
        for k in [
            "free_x_error_m",
            "free_v_error_mps",
            "stationary_h_error_m",
            "stationary_v_error_mps",
        ] {
            let x = r[2][k].as_f64().unwrap();
            let y = r[5][k].as_f64().unwrap();
            assert!(x / y > 3.8, "{k}: {x} {y}");
        }
    }
    #[test]
    fn atomic_cdf_never_smoothed() {
        let a = one(Case::Diverge, Method::Event, 4, true).unwrap();
        let b = one(Case::Diverge, Method::Event, 8, true).unwrap();
        assert!(
            compare1(&a, &b)["cdf_sup_front_clear_sink"][2]
                .as_f64()
                .unwrap()
                >= 0.25
        );
    }
}
