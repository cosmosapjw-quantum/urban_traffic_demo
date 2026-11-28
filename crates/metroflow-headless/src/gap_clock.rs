//! GCM-v0 research-only gap-conditioned mean-characteristic prototype.
use crate::active_kinetic::{Mobility, Rates};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

type Result<T> = std::result::Result<T, String>;

/// Equal-gap hazard is the previous density-square law. eta in [0,1).
pub fn gap_hazard(phi: f64, eta: f64, background: f64, beta: f64) -> Result<f64> {
    if !phi.is_finite()
        || !(0. ..=1.).contains(&phi)
        || !eta.is_finite()
        || !(0. ..1.).contains(&eta)
        || !background.is_finite()
        || background < 0.
        || !beta.is_finite()
        || beta < 0.
    {
        return Err("invalid gap closure".into());
    }
    // Direct normalized ratios avoid a large mean-gap intermediate in vacuum.
    let x = (1. - phi) * eta;
    let a = phi / (1. - x);
    let b = phi / (1. + x);
    let nu = background + beta * 0.5 * (a * a + b * b);
    if !nu.is_finite() {
        return Err("nonfinite gap hazard".into());
    }
    Ok(nu)
}
#[cfg(test)]
mod local_tests {
    use super::*;
    #[test]
    fn equal_gap_and_dispersion() {
        assert_eq!(gap_hazard(0.5, 0., 0., 0.8).unwrap(), 0.2);
        let x = gap_hazard(0.5, 0.8, 0., 0.8).unwrap();
        assert!(x > 0.2 && x < 0.8);
        assert_eq!(gap_hazard(0., 0.8, 0.1, 0.8).unwrap(), 0.1);
        assert!(gap_hazard(1.1, 0., 0., 1.).is_err());
        assert!(gap_hazard(0.5, 1., 0., 1.).is_err());
    }
}

/// Exact mean clock increment for a frozen local environment, via integrated u equation.
/// Lab step bounds and absolute roundoff allowance; not a general near-zero cancellation proof.
pub fn advance_clock(m: Mobility, r: Rates, speed: f64, h: f64) -> Result<(Mobility, f64)> {
    if !speed.is_finite() || speed <= 0. || !h.is_finite() || h <= 0. || h > 2. {
        return Err("invalid clock step".into());
    }
    let next = m.advance(r, h).map_err(|e| e.to_string())?;
    let k = r.alpha + r.nu;
    let pstar = r.alpha / k;
    let int_p = pstar * h + (m.p - pstar) * (-(-k * h).exp_m1()) / k;
    let integral = r.target * int_p - r.tau * (next.u - m.u);
    if !integral.is_finite() || integral < -1e-11 || integral > h + 1e-11 {
        return Err("clock distance outside physical bound".into());
    }
    Ok((next, speed * integral.clamp(0., h)))
}
#[cfg(test)]
mod integral_tests {
    use super::*;
    #[test]
    fn frozen_clock_matches_independent_rk4() {
        // Independent ODE integration of p,u,distance for normal bounded coefficients.
        for alpha in [0.1, 0.4, 1.] {
            for nu in [0., 0.3, 0.8] {
                for tau in [0.5, 2., 4.] {
                    for h in [0.25, 0.5, 1., 2.] {
                        let r = Rates {
                            alpha,
                            nu,
                            tau,
                            target: 0.9,
                        };
                        let m = Mobility { p: 0.3, u: 0.7 };
                        let (next, dx) = advance_clock(m, r, 10., h).unwrap();
                        let rhs = |x: [f64; 3]| {
                            [
                                alpha * (1. - x[0]) - nu * x[0],
                                (0.9 * x[0] - x[1]) / tau,
                                10. * x[1],
                            ]
                        };
                        let add = |x: [f64; 3], d: [f64; 3], s: f64| {
                            std::array::from_fn(|i| x[i] + s * d[i])
                        };
                        let mut y = [0.3, 0.7, 0.];
                        let dt = h / 512.;
                        for _ in 0..512 {
                            let a = rhs(y);
                            let b = rhs(add(y, a, dt / 2.));
                            let c = rhs(add(y, b, dt / 2.));
                            let d = rhs(add(y, c, dt));
                            for i in 0..3 {
                                y[i] += dt * (a[i] + 2. * b[i] + 2. * c[i] + d[i]) / 6.;
                            }
                        }
                        assert!(
                            (next.p - y[0]).abs() < 1e-8
                                && (next.u - y[1]).abs() < 1e-8
                                && (dx - y[2]).abs() < 1e-8
                        );
                    }
                }
            }
        }
    }
    #[test]
    fn stationary_freeflow_and_vacuum() {
        let m = Mobility { p: 1., u: 1. };
        let r = Rates {
            alpha: 0.4,
            nu: 0.,
            tau: 2.,
            target: 1.,
        };
        assert_eq!(advance_clock(m, r, 10., 1.).unwrap(), (m, 10.));
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum ClockMode {
    Dynamic,
    FrozenEntry,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Config {
    pub h: f64,
    pub eta: f64,
    pub mode: ClockMode,
    pub adaptive: bool,
    pub incident: bool,
    pub source_rate: f64,
}
impl Config {
    fn valid(self) -> bool {
        [0.25, 0.5, 1., 2.].contains(&self.h)
            && [0., 0.8].contains(&self.eta)
            && self.source_rate.is_finite()
            && (0. ..=10.).contains(&self.source_rate)
    }
}
const LENGTH: [f64; 3] = [100., 150., 80.];
const SPEED: f64 = 10.;
const FOOTPRINT: f64 = 5.;
const CAP: f64 = 1.2;
const LAG: f64 = 40.;
const MEDIUM: f64 = 20.;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct Mark {
    mass: f64,
    birth: f64,
    route: usize,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct Parcel {
    mark: Mark,
    due: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct Road {
    clock: f64,
    mobility: Mobility,
    queue: VecDeque<Parcel>,
}
impl Road {
    fn new() -> Self {
        Self {
            clock: 0.,
            mobility: Mobility { p: 1., u: 1. },
            queue: VecDeque::new(),
        }
    }
    fn stock(&self) -> f64 {
        self.queue.iter().map(|p| p.mark.mass).sum()
    }
    fn advance(&mut self, n: f64, k: f64, cfg: Config) -> Result<()> {
        if n < 0. || n > k + 1e-9 {
            return Err("road storage exceeded".into());
        }
        let nu = gap_hazard((n / k).min(1.), cfg.eta, 0., 0.8)?;
        let (m, dx) = advance_clock(
            self.mobility,
            Rates {
                alpha: 0.4,
                nu,
                tau: 2.,
                target: 1.,
            },
            SPEED,
            cfg.h,
        )?;
        self.mobility = m;
        self.clock += dx;
        if !self.clock.is_finite() {
            return Err("clock overflow".into());
        }
        Ok(())
    }
    fn admit(&mut self, mark: Mark, len: f64, mode: ClockMode, time: f64) -> Result<()> {
        if mark.mass <= 0.
            || !mark.mass.is_finite()
            || !mark.birth.is_finite()
            || mark.birth < 0.
            || mark.birth > time
            || mark.route > 1
        {
            return Err("invalid admission mark".into());
        }
        let due = match mode {
            ClockMode::Dynamic => self.clock + len,
            ClockMode::FrozenEntry => time + len / (SPEED * self.mobility.u),
        };
        if !due.is_finite() {
            return Err("unreachable frozen-entry cohort".into());
        }
        self.queue.push_back(Parcel { mark, due });
        Ok(())
    }
    fn cutoff(&self, mode: ClockMode, t: f64) -> f64 {
        match mode {
            ClockMode::Dynamic => self.clock,
            ClockMode::FrozenEntry => t,
        }
    }
    fn ready(&self, mode: ClockMode, t: f64) -> f64 {
        let c = self.cutoff(mode, t);
        self.queue
            .iter()
            .take_while(|p| p.due <= c)
            .map(|p| p.mark.mass)
            .sum()
    }
    fn drain(
        &mut self,
        mode: ClockMode,
        t: f64,
        quota: f64,
        unused: &mut f64,
    ) -> Result<Vec<Mark>> {
        let c = self.cutoff(mode, t);
        drain_prefix(&mut self.queue, c, quota, unused)
    }
}
/// Positive, birth-homogeneous splitting. Never discard small nonzero remainders.
fn drain_prefix(
    q: &mut VecDeque<Parcel>,
    cutoff: f64,
    mut quota: f64,
    unused: &mut f64,
) -> Result<Vec<Mark>> {
    if !quota.is_finite() || quota < 0. {
        return Err("invalid quota".into());
    }
    let mut out = Vec::new();
    while quota > 0. {
        let Some(front) = q.front_mut() else { break };
        if front.due > cutoff {
            break;
        }
        let mut mark = front.mark;
        if mark.mass <= quota {
            q.pop_front();
            quota -= mark.mass;
        } else {
            mark.mass = quota;
            let remaining = front.mark.mass - quota;
            if remaining == front.mark.mass {
                // Quota is an upper bound, not mandatory service. Do not invent a
                // representable transfer or remove stock when subtraction rounds back.
                *unused += quota;
                break;
            }
            if remaining <= 0. || remaining > front.mark.mass {
                return Err("invalid positive split".into());
            }
            front.mark.mass = remaining;
            quota = 0.;
        }
        out.push(mark);
    }
    Ok(out)
}
fn pending_mass(q: &VecDeque<Parcel>) -> f64 {
    q.iter().map(|p| p.mark.mass).sum()
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
struct Ledger {
    released: f64,
    released_birth: f64,
    completed: [f64; 2],
    completed_birth: f64,
    completed_age: [f64; 2],
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct Observation {
    stamp: f64,
    route: usize,
    mass: f64,
    age: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
struct Choice {
    stamp: f64,
    cutoff: f64,
    costs: [f64; 2],
    share0: f64,
    latest: Option<f64>,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
struct Metrics {
    peak_rows: usize,
    peak_storage: f64,
    max_mass_error: f64,
    max_birth_error: f64,
    peak_ready: f64,
    roundoff_unused_veh: f64,
    max_quota_excess_veh: f64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Sample {
    pub time_s: f64,
    pub released: f64,
    pub completed: f64,
    pub pending: f64,
    pub active: f64,
    pub share0: f64,
    pub stock: [f64; 3],
    pub u: [f64; 3],
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct State {
    config: Config,
    time: f64,
    roads: [Road; 3],
    pending: [VecDeque<Parcel>; 2],
    ledger: Ledger,
    observations: Vec<Observation>,
    choices: Vec<Choice>,
    share0: f64,
    metrics: Metrics,
    samples: Vec<Sample>,
}
impl State {
    pub fn new(config: Config) -> Result<Self> {
        if !config.valid() {
            return Err("invalid GCM lab config".into());
        }
        Ok(Self {
            config,
            time: 0.,
            roads: std::array::from_fn(|_| Road::new()),
            pending: std::array::from_fn(|_| VecDeque::new()),
            ledger: Ledger::default(),
            observations: Vec::new(),
            choices: Vec::new(),
            share0: 0.5,
            metrics: Metrics::default(),
            samples: Vec::new(),
        })
    }
    fn choose(&mut self) {
        if !self.config.adaptive || self.time % MEDIUM != 0. {
            return;
        }
        let cutoff = self.time - LAG;
        let mut mass = [0.; 2];
        let mut age = [0.; 2];
        let mut latest: Option<f64> = None;
        for o in &self.observations {
            if o.stamp <= cutoff {
                mass[o.route] += o.mass;
                age[o.route] += o.age;
                latest = Some(latest.map_or(o.stamp, |t| t.max(o.stamp)));
            }
        }
        let costs = std::array::from_fn(|i| {
            if mass[i] > 0. {
                age[i] / mass[i]
            } else {
                (LENGTH[i] + LENGTH[2]) / SPEED
            }
        });
        // Logit target; stable at extreme costs. Only observed, completed trip ages.
        let min = costs[0].min(costs[1]);
        let w = costs.map(|c| (-(c - min) / 20.).exp());
        let target = w[0] / (w[0] + w[1]);
        self.share0 = 0.5 * self.share0 + 0.5 * target;
        self.choices.push(Choice {
            stamp: self.time,
            cutoff,
            costs,
            share0: self.share0,
            latest,
        });
    }
    fn release(&mut self) {
        let h = self.config.h;
        if self.time >= 300. {
            return;
        }
        let m = self.config.source_rate * h.min(300. - self.time);
        let x = m * self.share0;
        let split = [x, m - x];
        self.ledger.released += m;
        self.ledger.released_birth += m * self.time;
        for (route, mass) in split.into_iter().enumerate() {
            if mass > 0. {
                self.pending[route].push_back(Parcel {
                    mark: Mark {
                        mass,
                        birth: self.time,
                        route,
                    },
                    due: 0.,
                });
            }
        }
    }
    fn complete(&mut self, mark: Mark, stamp: f64) {
        self.ledger.completed[mark.route] += mark.mass;
        self.ledger.completed_birth += mark.mass * mark.birth;
        let age = mark.mass * (stamp - mark.birth);
        self.ledger.completed_age[mark.route] += age;
        // Record individual aggregate exit increments, not driver objects.
        self.observations.push(Observation {
            stamp,
            route: mark.route,
            mass: mark.mass,
            age,
        });
    }
    fn verify(&mut self) -> Result<()> {
        let stock = self.roads.each_ref().map(Road::stock);
        let pending = self
            .pending
            .each_ref()
            .map(pending_mass)
            .iter()
            .sum::<f64>();
        let active = stock.iter().sum::<f64>();
        let complete = self.ledger.completed.iter().sum::<f64>();
        let birth = self
            .roads
            .iter()
            .flat_map(|r| r.queue.iter())
            .chain(self.pending.iter().flat_map(|q| q.iter()))
            .map(|p| p.mark.mass * p.mark.birth)
            .sum::<f64>();
        let mass_error = (self.ledger.released - (active + pending + complete)).abs();
        let birth_error =
            (self.ledger.released_birth - (birth + self.ledger.completed_birth)).abs();
        if mass_error > 1e-9 * self.ledger.released.max(1.)
            || birth_error > 1e-9 * self.ledger.released_birth.max(1.)
        {
            return Err(format!(
                "mass/birth conservation {mass_error} {birth_error}"
            ));
        }
        self.metrics.max_mass_error = self.metrics.max_mass_error.max(mass_error);
        self.metrics.max_birth_error = self.metrics.max_birth_error.max(birth_error);
        let mut rows = self.pending.iter().map(|q| q.len()).sum::<usize>();
        for i in 0..3 {
            let k = LENGTH[i] / FOOTPRINT;
            if stock[i] < 0. || stock[i] > k + 1e-9 {
                return Err("storage bound".into());
            }
            self.metrics.peak_storage = self.metrics.peak_storage.max(stock[i] / k);
            rows += self.roads[i].queue.len();
        }
        self.metrics.peak_rows = self.metrics.peak_rows.max(rows);
        if self.time % MEDIUM == 0. {
            self.samples.push(Sample {
                time_s: self.time,
                released: self.ledger.released,
                completed: complete,
                pending,
                active,
                share0: self.share0,
                stock,
                u: self.roads.each_ref().map(|r| r.mobility.u),
            });
        }
        Ok(())
    }
    fn check_quota(&mut self, actual: f64, quota: f64) -> Result<()> {
        let excess = (actual - quota).max(0.);
        self.metrics.max_quota_excess_veh = self.metrics.max_quota_excess_veh.max(excess);
        if !actual.is_finite() || excess > 1e-9 {
            return Err("actual quota excess".into());
        }
        Ok(())
    }
    pub fn step(&mut self) -> Result<()> {
        let cfg = self.config;
        let t = self.time;
        let end = t + cfg.h;
        if end > 900. {
            return Err("lab horizon exceeded".into());
        }
        self.choose();
        let old = self.roads.each_ref().map(Road::stock);
        self.release();
        for i in 0..3 {
            self.roads[i].advance(old[i], LENGTH[i] / FOOTPRINT, cfg)?;
        }
        // Snapshot send/receive. Incoming room is computed from pre-step stock only.
        let trunk_cap = if cfg.incident && (120. ..200.).contains(&t) {
            0.35
        } else {
            CAP
        };
        let ready = self.roads.each_ref().map(|r| r.ready(cfg.mode, end));
        self.metrics.peak_ready = self.metrics.peak_ready.max(ready.iter().sum());
        let sink = ready[2].min(trunk_cap * cfg.h);
        let outgoing =
            self.roads[2].drain(cfg.mode, end, sink, &mut self.metrics.roundoff_unused_veh)?;
        self.check_quota(outgoing.iter().map(|m| m.mass).sum(), sink)?;
        for m in outgoing {
            self.complete(m, end);
        }
        let offer = [ready[0].min(CAP * cfg.h), ready[1].min(CAP * cfg.h)];
        let sum = offer[0] + offer[1];
        let room = (LENGTH[2] / FOOTPRINT - old[2]).max(0.);
        let supply = (trunk_cap * cfg.h).min(room);
        let factor = if sum > 0. { (supply / sum).min(1.) } else { 0. };
        let mut trunk_in = 0.;
        for i in 0..2 {
            let assigned = offer[i] * factor;
            let transfers = self.roads[i].drain(
                cfg.mode,
                end,
                assigned,
                &mut self.metrics.roundoff_unused_veh,
            )?;
            let actual = transfers.iter().map(|m| m.mass).sum();
            self.check_quota(actual, assigned)?;
            trunk_in += actual;
            for m in transfers {
                self.roads[2].admit(m, LENGTH[2], cfg.mode, end)?;
            }
        }
        self.check_quota(trunk_in, supply)?;
        for i in 0..2 {
            let room = (LENGTH[i] / FOOTPRINT - old[i]).max(0.);
            let assigned = (CAP * cfg.h).min(room);
            let admit = drain_prefix(
                &mut self.pending[i],
                0.,
                assigned,
                &mut self.metrics.roundoff_unused_veh,
            )?;
            self.check_quota(admit.iter().map(|m| m.mass).sum(), assigned)?;
            for m in admit {
                self.roads[i].admit(m, LENGTH[i], cfg.mode, end)?;
            }
        }
        self.time = end;
        self.verify()
    }
    pub fn run_until(&mut self, end: f64) -> Result<()> {
        if !end.is_finite() || end < self.time || end > 900. || end % self.config.h != 0. {
            return Err("invalid lab stop".into());
        }
        while self.time < end {
            self.step()?;
        }
        Ok(())
    }
    pub fn receipt(&self) -> serde_json::Value {
        let complete = self.ledger.completed.iter().sum::<f64>();
        let total_age = self.ledger.completed_age.iter().sum::<f64>();
        serde_json::json!({"model_identity":"gcm-gap-clock-lab-v0","status":"EXECUTED_FOR_RESEARCH",
            "config":self.config,"time_s":self.time,"released":self.ledger.released,"released_birth_veh_s":self.ledger.released_birth,
            "completed":complete,"completed_by_route":self.ledger.completed,"completed_birth_veh_s":self.ledger.completed_birth,
            "completed_age_veh_s":total_age,"conditional_mean_s":if complete>0.{Some(total_age/complete)}else{None},
            "pending":self.pending.iter().map(pending_mass).sum::<f64>(),"active":self.roads.iter().map(Road::stock).sum::<f64>(),
            "metrics":self.metrics,"choices":self.choices,"samples":self.samples,"observation_records":self.observations.len(),
            "scope":"single-class two-path merge; shared mean clock, not velocity-resolved kinetic or city acceptance"})
    }
}

/// Actual admission and readiness of two independent entry cohorts in free flow.
pub fn free_flow_pulses(h: f64, mode: ClockMode) -> Result<Vec<f64>> {
    if ![0.25, 0.5, 1.].contains(&h) {
        return Err("pulse grid".into());
    }
    let mut r = Road::new();
    let mut t = 0.;
    let mut exits = Vec::new();
    let rates = Rates {
        alpha: 0.4,
        nu: 0.,
        tau: 2.,
        target: 1.,
    };
    while t < 30. {
        if t == 0. || t == 3. {
            r.admit(
                Mark {
                    mass: 0.125,
                    birth: t,
                    route: 0,
                },
                100.,
                mode,
                t,
            )?;
        }
        let (m, dx) = advance_clock(r.mobility, rates, 10., h)?;
        r.mobility = m;
        r.clock += dx;
        t += h;
        for _ in r.drain(mode, t, 1., &mut 0.)? {
            exits.push(t);
        }
    }
    Ok(exits)
}
#[cfg(test)]
mod network_tests {
    use super::*;
    fn config() -> Config {
        Config {
            h: 1.,
            eta: 0.8,
            mode: ClockMode::Dynamic,
            adaptive: true,
            incident: true,
            source_rate: 1.,
        }
    }
    #[test]
    fn actual_freeflow_pulses_not_sealed() {
        for h in [1., 0.5, 0.25] {
            for mode in [ClockMode::Dynamic, ClockMode::FrozenEntry] {
                assert_eq!(free_flow_pulses(h, mode).unwrap(), [10., 13.]);
            }
        }
    }
    #[test]
    fn causal_choice_does_not_use_hidden_observation() {
        let mut a = State::new(config()).unwrap();
        a.time = 60.;
        a.observations.push(Observation {
            stamp: 10.,
            route: 0,
            mass: 1.,
            age: 30.,
        });
        let mut b = a.clone();
        b.observations.push(Observation {
            stamp: 50.,
            route: 0,
            mass: 1.,
            age: 1e6,
        });
        a.choose();
        b.choose();
        assert_eq!(a.choices, b.choices);
        assert_eq!(a.choices[0].latest, Some(10.));
    }
    #[test]
    fn positive_marks_and_quota() {
        let mut q = VecDeque::from([Parcel {
            mark: Mark {
                mass: 2.,
                birth: 7.,
                route: 0,
            },
            due: 1.,
        }]);
        let no = drain_prefix(&mut q, 0., 1., &mut 0.).unwrap();
        assert!(no.is_empty());
        let a = drain_prefix(&mut q, 1., 0.75, &mut 0.).unwrap();
        assert_eq!(a[0].mass, 0.75);
        assert_eq!(q[0].mark.mass, 1.25);
        assert_eq!(
            a[0].mass * a[0].birth + q[0].mark.mass * q[0].mark.birth,
            14.
        );
    }
    #[test]
    fn quota_below_representable_split_retains_stock() {
        let mut q = VecDeque::from([Parcel {
            mark: Mark {
                mass: 1.,
                birth: 2.,
                route: 0,
            },
            due: 0.,
        }]);
        let mut unused = 0.;
        let sent = drain_prefix(&mut q, 0., 1e-20, &mut unused).unwrap();
        assert_eq!(unused, 1e-20);
        assert!(sent.is_empty());
        assert_eq!(q[0].mark.mass, 1.);
    }
    #[test]
    fn actual_network_conservation_and_overload() {
        let mut x = State::new(config()).unwrap();
        x.run_until(900.).unwrap();
        assert!((x.ledger.released - 300.).abs() < 1e-8);
        let mut over = config();
        over.source_rate = 4.;
        let mut y = State::new(over).unwrap();
        y.run_until(900.).unwrap();
        assert!((y.ledger.released - 1200.).abs() < 1e-8);
        assert!(y.ledger.completed.iter().sum::<f64>() < 1200.);
        assert!(
            y.pending.iter().map(pending_mass).sum::<f64>()
                + y.roads.iter().map(Road::stock).sum::<f64>()
                > 0.
        );
    }
    #[test]
    fn actual_checkpoint_continuation() {
        let mut a = State::new(config()).unwrap();
        a.run_until(180.).unwrap();
        let bytes = serde_json::to_vec(&a).unwrap();
        let mut b: State = serde_json::from_slice(&bytes).unwrap();
        a.run_until(900.).unwrap();
        b.run_until(900.).unwrap();
        // Numerical equality of semantic ledger, not a byte-wire claim.
        let a = a.receipt();
        let b = b.receipt();
        for k in [
            "released",
            "completed",
            "completed_birth_veh_s",
            "completed_age_veh_s",
            "pending",
            "active",
        ] {
            let x = a[k].as_f64().unwrap();
            let y = b[k].as_f64().unwrap();
            assert!((x - y).abs() < 1e-8 * x.abs().max(1.), "{k}: {x} != {y}");
        }
    }
}
