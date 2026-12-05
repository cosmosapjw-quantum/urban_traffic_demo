//! Vehicle-trip causal memory. Time is in seconds. No observer buffer is consulted.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

type R<T> = Result<T, String>;
const VERSION: &str = "metroflow-trip-information/v1";
fn require(ok: bool, error: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(error.to_owned())
    }
}
fn time(t: f64) -> bool {
    t.is_finite() && t >= 0.
}
fn unit(a: f64) -> bool {
    (0. ..=1.).contains(&a)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Finite,
    Instant,
    Frozen,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Config {
    pub mode: Mode,
    pub tau_s: f64,
    pub kappa: f64,
    pub latency_s: f64,
    pub refresh_s: f64,
    pub seed: u64,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Finite,
            tau_s: 120.,
            kappa: 1.,
            latency_s: 60.,
            refresh_s: 60.,
            seed: 7,
        }
    }
}
impl Config {
    fn check(&self) -> R<()> {
        require(
            time(self.tau_s)
                && (self.mode != Mode::Finite || self.tau_s > 0.)
                && (self.mode != Mode::Instant || self.tau_s == 0.)
                && time(self.kappa)
                && time(self.latency_s)
                && time(self.refresh_s)
                && self.refresh_s > 0.,
            "invalid causal memory configuration",
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub profile: u32,
    pub cell: u32,
    pub epoch: u32,
    pub source_s: f64,
    pub travel_s: f64,
}
impl Observation {
    fn key(&self) -> u64 {
        (u64::from(self.profile) << 32) | u64::from(self.cell)
    }
    fn check(&self, c: &Config) -> R<()> {
        let sample = f64::from(self.epoch) * c.refresh_s;
        require(
            time(self.source_s)
                && self.source_s == sample
                && time(sample + c.latency_s)
                && time(self.travel_s),
            "invalid source epoch or travel time",
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Leg {
    pub cell: u32,
    pub free_s: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Proposal {
    time_s: f64,
    old: u32,
    new: u32,
}

/// Sparse trip IDs map to SoA slots. The route suffix library and observations are shared.
/// Maps iterate in key order for the canonical checkpoint; event ties use (profile,cell,epoch).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InternalState {
    version: String,
    config: Config,
    now_s: f64,
    slots: BTreeMap<u32, usize>,
    profiles: Vec<u32>,
    routes: Vec<u32>,
    offsets: Vec<Option<usize>>,
    last_s: Vec<f64>,
    activity: Vec<f64>,
    driver: Vec<f64>,
    live: Vec<bool>,
    next_review_s: Vec<f64>,
    last_attempt_s: Vec<Option<f64>>,
    evaluations: Vec<u8>,
    switches: Vec<u8>,
    route_table: BTreeMap<u32, Vec<Leg>>,
    latest: BTreeMap<u64, Observation>,
    pending: Vec<Observation>,
    proposals: BTreeMap<u32, Proposal>,
}
fn driver(known: f64, free: f64) -> f64 {
    let excess = (known - free).max(0.);
    if excess == 0. {
        0.
    } else {
        1. / (1. + free.max(1.) / excess)
    }
}
impl InternalState {
    pub fn new(config: Config) -> R<Self> {
        config.check()?;
        Ok(Self {
            version: VERSION.into(),
            config,
            now_s: 0.,
            slots: BTreeMap::new(),
            profiles: vec![],
            routes: vec![],
            offsets: vec![],
            last_s: vec![],
            activity: vec![],
            driver: vec![],
            live: vec![],
            next_review_s: vec![],
            last_attempt_s: vec![],
            evaluations: vec![],
            switches: vec![],
            route_table: BTreeMap::new(),
            latest: BTreeMap::new(),
            pending: vec![],
            proposals: BTreeMap::new(),
        })
    }
    pub fn begin_trip(&mut self, id: u32, t: f64, profile: u32, route: u32) -> R<()> {
        require(!self.slots.contains_key(&id), "duplicate trip ID")?;
        self.advance(t)?;
        self.slots.insert(id, self.live.len());
        self.profiles.push(profile);
        self.routes.push(route);
        self.offsets.push(None);
        self.last_s.push(t);
        self.activity.push(0.);
        self.driver.push(0.);
        self.live.push(true);
        self.next_review_s.push(t);
        self.last_attempt_s.push(None);
        self.evaluations.push(0);
        self.switches.push(0);
        Ok(())
    }
    fn slot(&self, id: u32) -> R<usize> {
        self.slots
            .get(&id)
            .copied()
            .filter(|&i| self.live[i])
            .ok_or_else(|| "unknown or absorbed trip".to_owned())
    }
    fn value_at(&self, i: usize, t: f64) -> f64 {
        if self.config.mode == Mode::Finite {
            let fraction = -(-(t - self.last_s[i]) / self.config.tau_s).exp_m1();
            self.activity[i] + (self.driver[i] - self.activity[i]) * fraction
        } else {
            self.activity[i]
        }
    }
    fn advance_one(&mut self, i: usize, t: f64) {
        self.activity[i] = self.value_at(i, t);
        self.last_s[i] = t;
    }
    fn change(&mut self, i: usize, t: f64, u: f64) {
        self.advance_one(i, t);
        self.driver[i] = u;
        if self.config.mode == Mode::Instant {
            self.activity[i] = u;
        }
    }
    pub fn register_route(&mut self, route: u32, legs: Vec<Leg>) -> R<()> {
        require(
            !legs.is_empty()
                && legs.iter().all(|l| time(l.free_s))
                && legs.iter().map(|l| l.free_s).sum::<f64>().is_finite(),
            "invalid route legs",
        )?;
        if let Some(previous) = self.route_table.get(&route) {
            return require(previous == &legs, "route handle identity collision");
        }
        self.route_table.insert(route, legs);
        Ok(())
    }
    fn suffix_driver(&self, i: usize) -> f64 {
        let legs = &self.route_table[&self.routes[i]][self.offsets[i].unwrap()..];
        let base = u64::from(self.profiles[i]) << 32;
        let observed = |l: &Leg| {
            self.latest
                .get(&(base | u64::from(l.cell)))
                .map_or(l.free_s, |m| m.travel_s)
        };
        let scale = legs
            .iter()
            .fold(1_f64, |a, l| a.max(l.free_s).max(observed(l)));
        let (known, free) = legs.iter().fold((0., 0.), |(a, b), l| {
            (a + observed(l) / scale, b + l.free_s / scale)
        });
        let excess = (known - free).max(0.);
        if excess == 0. {
            0.
        } else {
            1. / (1. + free.max(1. / scale) / excess)
        }
    }
    /// Subscribe the trip to the suffix. Unsupported cells use static free-time priors.
    pub fn bind_suffix(&mut self, id: u32, t: f64, route: u32, offset: usize) -> R<()> {
        let i = self.slot(id)?;
        require(
            self.route_table
                .get(&route)
                .is_some_and(|p| offset < p.len()),
            "unknown route handle or invalid offset",
        )?;
        self.advance(t)?;
        self.routes[i] = route;
        self.offsets[i] = Some(offset);
        let u = self.suffix_driver(i);
        self.change(i, t, u);
        Ok(())
    }
    /// An external causal owner may supply both quantities directly at each driver-changing event.
    /// This detaches the registered suffix; subsequent releases then require external callbacks.
    pub fn on_context(
        &mut self,
        id: u32,
        t: f64,
        route: u32,
        known_cost_s: f64,
        free_s: f64,
    ) -> R<()> {
        let i = self.slot(id)?;
        require(
            time(known_cost_s) && time(free_s),
            "invalid external suffix prediction",
        )?;
        self.advance(t)?;
        self.routes[i] = route;
        self.offsets[i] = None;
        self.change(i, t, driver(known_cost_s, free_s));
        Ok(())
    }
    /// Called at the actual source instant. Only advance() can release it to the receiver.
    pub fn publish(&mut self, obs: Observation) -> R<()> {
        obs.check(&self.config)?;
        let key = obs.key();
        require(
            !self.latest.get(&key).is_some_and(|m| m.epoch >= obs.epoch)
                && !self
                    .pending
                    .iter()
                    .any(|m| m.key() == key && m.epoch >= obs.epoch),
            "duplicate or out-of-order observation",
        )?;
        self.advance(obs.source_s)?;
        self.pending.push(obs);
        self.pending.sort_by_key(|m| (m.epoch, m.profile, m.cell));
        Ok(())
    }
    pub fn advance(&mut self, t: f64) -> R<()> {
        require(
            time(t) && t >= self.now_s,
            "nonfinite, negative or reversed clock",
        )?;
        let due = self
            .pending
            .partition_point(|m| m.source_s + self.config.latency_s <= t);
        let delivered: Vec<_> = self.pending.drain(..due).collect();
        for m in delivered {
            let (p, cell, release) = (m.profile, m.cell, m.source_s + self.config.latency_s);
            self.latest.insert(m.key(), m);
            for i in 0..self.live.len() {
                if !self.live[i] || self.profiles[i] != p {
                    continue;
                }
                let Some(off) = self.offsets[i] else { continue };
                if self.route_table[&self.routes[i]][off..]
                    .iter()
                    .any(|l| l.cell == cell)
                {
                    let u = self.suffix_driver(i);
                    self.change(i, release, u);
                }
            }
        }
        self.now_s = t;
        Ok(())
    }
    /// The stable route registry entries for every initialized, nonabsorbed trip.
    pub fn active_routes(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        self.slots
            .iter()
            .filter_map(|(&id, &i)| self.live[i].then_some((id, self.routes[i])))
    }
    /// Read the current held-driver trajectory without affecting a scientific state byte.
    /// A pending release must be applied by the canonical owner before it can be observed.
    pub fn activity_snapshot(&self, id: u32, t: f64) -> Option<f64> {
        let i = self.slot(id).ok()?;
        if !time(t)
            || t < self.last_s[i]
            || self
                .pending
                .first()
                .is_some_and(|m| m.source_s + self.config.latency_s <= t)
        {
            return None;
        }
        Some(self.value_at(i, t))
    }
    pub fn activity_at(&mut self, id: u32, t: f64) -> R<f64> {
        let i = self.slot(id)?;
        self.advance(t)?;
        Ok(self.value_at(i, t))
    }
    pub fn attempt(&mut self, id: u32, t: f64) -> R<bool> {
        let i = self.slot(id)?;
        self.advance(t)?;
        if t < self.next_review_s[i] || self.evaluations[i] >= 32 || self.switches[i] >= 2 {
            return Ok(false);
        }
        self.evaluations[i] += 1;
        self.last_attempt_s[i] = Some(t);
        self.next_review_s[i] = t + 300.;
        self.proposals.remove(&id);
        Ok(true)
    }
    pub fn propose(&mut self, id: u32, t: f64, new_route: u32) -> R<()> {
        let i = self.slot(id)?;
        require(
            t == self.now_s
                && self.last_attempt_s[i] == Some(t)
                && new_route != self.routes[i]
                && !self.proposals.contains_key(&id),
            "invalid proposal clock or route",
        )?;
        self.proposals.insert(
            id,
            Proposal {
                time_s: t,
                old: self.routes[i],
                new: new_route,
            },
        );
        Ok(())
    }
    /// Call only after physical route legality and registry reservation have succeeded.
    pub fn accept_switch(&mut self, id: u32, t: f64, new_route: u32) -> R<()> {
        let i = self.slot(id)?;
        require(
            t == self.now_s
                && self.last_attempt_s[i] == Some(t)
                && self.switches[i] < 2
                && self.proposals.get(&id).is_some_and(|p| {
                    p.time_s == t && p.old == self.routes[i] && p.new == new_route
                }),
            "missing or stale same-event proposal",
        )?;
        self.proposals.remove(&id);
        self.switches[i] += 1;
        self.routes[i] = new_route;
        self.offsets[i] = None;
        self.last_attempt_s[i] = None;
        Ok(())
    }
    pub fn absorb(&mut self, id: u32, t: f64) -> R<()> {
        let i = self.slot(id)?;
        self.advance(t)?;
        self.advance_one(i, t);
        self.live[i] = false;
        self.proposals.remove(&id);
        Ok(())
    }
    pub fn encode(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("canonical trip state has finite values and integer keys")
    }
    pub fn restore(bytes: &[u8], expected: &Config) -> R<Self> {
        let s: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        require(
            s.version == VERSION && &s.config == expected && time(s.now_s),
            "checkpoint model/config/clock mismatch",
        )?;
        s.config.check()?;
        let n = s.live.len();
        let lengths = [
            s.slots.len(),
            s.profiles.len(),
            s.routes.len(),
            s.offsets.len(),
            s.last_s.len(),
            s.activity.len(),
            s.driver.len(),
            s.next_review_s.len(),
            s.last_attempt_s.len(),
            s.evaluations.len(),
            s.switches.len(),
        ];
        require(
            lengths.iter().all(|&v| v == n),
            "checkpoint trip columns differ",
        )?;
        let mut ids: Vec<_> = s.slots.values().copied().collect();
        ids.sort_unstable();
        require(
            ids.into_iter().eq(0..n),
            "checkpoint repeated or missing slot",
        )?;
        for legs in s.route_table.values() {
            require(
                !legs.is_empty()
                    && legs.iter().all(|l| time(l.free_s))
                    && legs.iter().map(|l| l.free_s).sum::<f64>().is_finite(),
                "checkpoint route legs invalid",
            )?;
        }
        for i in 0..n {
            require(
                time(s.last_s[i])
                    && s.last_s[i] <= s.now_s
                    && unit(s.activity[i])
                    && unit(s.driver[i])
                    && s.offsets[i].is_none_or(|k| {
                        s.route_table.get(&s.routes[i]).is_some_and(|r| k < r.len())
                    })
                    && time(s.next_review_s[i])
                    && s.evaluations[i] <= 32
                    && s.switches[i] <= 2
                    && s.switches[i] <= s.evaluations[i]
                    && s.last_attempt_s[i].is_none_or(|t| time(t) && t <= s.now_s),
                "checkpoint invalid trip or stale route handle",
            )?;
        }
        for (key, m) in &s.latest {
            m.check(&s.config)?;
            require(
                *key == m.key() && m.source_s + s.config.latency_s <= s.now_s,
                "checkpoint contains unreleased observation",
            )?;
        }
        let mut prior = None;
        for m in &s.pending {
            m.check(&s.config)?;
            let order = (m.epoch, m.profile, m.cell);
            require(
                prior.is_none_or(|p| p < order)
                    && m.source_s <= s.now_s
                    && m.source_s + s.config.latency_s >= s.now_s
                    && s.latest.get(&m.key()).is_none_or(|p| p.epoch < m.epoch),
                "checkpoint invalid pending source or order",
            )?;
            prior = Some(order);
        }
        for (&id, p) in &s.proposals {
            let i = s.slot(id)?;
            require(
                s.routes[i] == p.old
                    && p.old != p.new
                    && s.last_attempt_s[i] == Some(p.time_s)
                    && p.time_s <= s.now_s,
                "checkpoint proposal identity mismatch",
            )?;
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn observation(profile: u32, cell: u32, epoch: u32, cost: f64) -> Observation {
        Observation {
            profile,
            cell,
            epoch,
            source_s: 60. * f64::from(epoch),
            travel_s: cost,
        }
    }
    fn trip(c: Config) -> InternalState {
        let mut s = InternalState::new(c).unwrap();
        s.register_route(
            1,
            vec![Leg {
                cell: 4,
                free_s: 100.,
            }],
        )
        .unwrap();
        s.begin_trip(999, 0., 2, 1).unwrap();
        s.bind_suffix(999, 0., 1, 0).unwrap();
        s
    }

    #[test]
    fn adaptive_internal_unreleased_support_and_fixed_driver() {
        let mut left = trip(Config::default());
        let mut right = left.clone();
        left.publish(observation(2, 4, 0, 400.)).unwrap();
        right.publish(observation(2, 4, 0, 100.)).unwrap();
        right.publish(observation(1, 4, 0, 10000.)).unwrap();
        right.publish(observation(2, 3, 0, 10000.)).unwrap();
        for t in [0., 30., 59.999, 60.] {
            assert_eq!(
                left.activity_at(999, t).unwrap().to_bits(),
                right.activity_at(999, t).unwrap().to_bits()
            );
        }
        let l = left.activity_at(999, 180.).unwrap();
        assert!((l - 0.75 * (1. - (-1_f64).exp())).abs() < 2e-16);
        assert_eq!(right.activity_at(999, 180.).unwrap(), 0.);
        assert!(left.attempt(999, 180.).unwrap());
        assert!(!left.attempt(999, 200.).unwrap());
    }
    #[test]
    fn adaptive_internal_all_driver_changing_events_have_left_trace() {
        let mut s = trip(Config::default());
        s.on_context(999, 0., 1, 400., 100.).unwrap();
        let a = 0.75 * (1. - (-0.5_f64).exp());
        s.on_context(999, 60., 1, 100., 100.).unwrap();
        assert!((s.activity_at(999, 60.).unwrap() - a).abs() < 2e-16);
        s.register_route(
            2,
            vec![Leg {
                cell: 7,
                free_s: 50.,
            }],
        )
        .unwrap();
        assert!(s.attempt(999, 120.).unwrap());
        s.propose(999, 120., 2).unwrap();
        s.accept_switch(999, 120., 2).unwrap();
        s.bind_suffix(999, 120., 2, 0).unwrap();
        assert!((s.activity_at(999, 120.).unwrap() - a * (-0.5_f64).exp()).abs() < 2e-16);
        s.absorb(999, 120.).unwrap();
        assert!(s.activity_at(999, 120.).is_err());
        assert!(s.begin_trip(999, 120., 2, 1).is_err());
    }
    #[test]
    fn adaptive_internal_limit_frozen_and_bad_messages() {
        for (mode, tau, expected) in [(Mode::Instant, 0., 0.75), (Mode::Frozen, 120., 0.)] {
            let mut s = trip(Config {
                mode,
                tau_s: tau,
                ..Config::default()
            });
            let m = observation(2, 4, 0, 400.);
            s.publish(m.clone()).unwrap();
            assert!(s.publish(m.clone()).is_err());
            s.advance(60.).unwrap();
            assert!(s.publish(m).is_err());
            assert_eq!(s.activity_at(999, 60.).unwrap(), expected);
            s.publish(observation(1, 3, 2, 5.)).unwrap();
            assert!(s.publish(observation(2, 4, 1, 5.)).is_err());
            for t in [f64::NAN, -1., f64::INFINITY] {
                assert!(s.advance(t).is_err());
            }
            assert!(s.publish(observation(2, 4, 3, f64::NAN)).is_err());
        }
    }
    #[test]
    fn adaptive_restart_pending_message_proposal_and_identity() {
        let c = Config::default();
        let mut s = trip(c);
        s.register_route(
            2,
            vec![
                Leg {
                    cell: 4,
                    free_s: 100.,
                },
                Leg {
                    cell: 7,
                    free_s: 5.,
                },
            ],
        )
        .unwrap();
        s.publish(observation(2, 4, 0, 400.)).unwrap();
        assert!(s.attempt(999, 30.).unwrap());
        s.propose(999, 30., 2).unwrap();
        let data = s.encode();
        let mut restored = InternalState::restore(&data, &c).unwrap();
        assert_eq!(data, restored.encode());
        for x in [&mut s, &mut restored] {
            x.accept_switch(999, 30., 2).unwrap();
            x.bind_suffix(999, 30., 2, 0).unwrap();
            x.advance(62.).unwrap();
            assert!(x.activity_at(999, 90.).unwrap() > 0.);
        }
        assert_eq!(s.encode(), restored.encode());
        assert!(InternalState::restore(&data, &Config { seed: 11, ..c }).is_err());
        for (key, value) in [
            ("version", serde_json::json!("old")),
            ("routes", serde_json::json!([9999])),
            ("slots", serde_json::json!({"999":5})),
        ] {
            let mut json: serde_json::Value = serde_json::from_slice(&data).unwrap();
            json[key] = value;
            assert!(
                InternalState::restore(&serde_json::to_vec(&json).unwrap(), &c).is_err(),
                "{key}"
            );
        }
        let empty = InternalState::new(c).unwrap();
        assert_eq!(empty, InternalState::restore(&empty.encode(), &c).unwrap());
    }
    #[test]
    fn adaptive_restart_all_attempts_and_no_observer_roundoff() {
        let c = Config::default();
        let mut left = trip(c);
        left.on_context(999, 0., 1, 600., 100.).unwrap();
        let mut right = left.clone();
        for i in 0..256 {
            right.activity_at(999, f64::from(i)).unwrap();
        }
        assert_eq!(
            left.activity_at(999, 256.).unwrap(),
            right.activity_at(999, 256.).unwrap()
        );
        for k in 0..32 {
            assert!(left.attempt(999, 300. + 300. * f64::from(k)).unwrap());
        }
        assert!(!left.attempt(999, 100000.).unwrap());
    }
}
