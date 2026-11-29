//! G08 research comparison: positive preferred-speed atoms on a conditional
//! shared mobility clock, and matched mean/static comparators.
use super::*;
use crate::{
    active_kinetic::{Mobility, Rates},
    gap_clock::{advance_clock, gap_hazard},
};
pub const S: u64 = 1_000_000_000;
const FLOOR: f64 = 1. / 3.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Arm {
    P3Static,
    P1Vacuum,
    P2Vacuum,
    P1Eta0,
    P1Eta8,
    P2Eta0,
    P2Eta8,
}
pub const ARMS: [Arm; 7] = [
    Arm::P3Static,
    Arm::P1Vacuum,
    Arm::P2Vacuum,
    Arm::P1Eta0,
    Arm::P1Eta8,
    Arm::P2Eta0,
    Arm::P2Eta8,
];
impl Arm {
    fn dynamic(self) -> bool {
        self != Self::P3Static
    }
    fn model(self) -> SpeedModel {
        match self {
            Self::P2Vacuum | Self::P2Eta0 | Self::P2Eta8 => SpeedModel::Mean,
            _ => SpeedModel::Exact,
        }
    }
    fn beta(self) -> f64 {
        if matches!(self, Self::P1Vacuum | Self::P2Vacuum | Self::P3Static) {
            0.
        } else {
            0.8
        }
    }
    fn eta(self) -> f64 {
        if matches!(self, Self::P1Eta8 | Self::P2Eta8) {
            0.8
        } else {
            0.
        }
    }
}
fn threshold(length: u64, k: u64, v: u64) -> Result<u64> {
    if length == 0 || k == 0 || v == 0 {
        return Err("nonpositive threshold input".into());
    }
    let num = length.checked_mul(S).ok_or("clock threshold overflow")?;
    let den = k.checked_mul(v).ok_or("clock denominator overflow")?;
    Ok(num.div_ceil(den))
}
#[cfg(test)]
mod threshold_tests {
    use super::*;
    #[test]
    fn vacuum_threshold_equals_g05_discrete_readiness() {
        for l in [80, 100, 150] {
            for k in [1, 2, 4] {
                for j in [1, 2, 4, 8] {
                    for v in 1..32 {
                        let dt = j * S / TICKS;
                        assert_eq!(
                            threshold(l, k, v).unwrap().div_ceil(dt),
                            delay(l * TICKS, k * j, v).unwrap()
                        );
                    }
                }
            }
        }
        assert!(threshold(100, 1, 0).is_err());
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClockSample {
    pub tick: u64,
    pub pre_occupied: u64,
    pub phi: f64,
    pub nu_per_s: f64,
    pub p: f64,
    pub u: f64,
    pub next_p: f64,
    pub next_u: f64,
    pub clock_before: u64,
    pub increment: u64,
    pub clock_after: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TravelResidual {
    pub due_clock: u64,
    pub mark: Mark,
    pub mass: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClockReceipt {
    pub arm: Arm,
    pub clock: u64,
    pub p: f64,
    pub u: f64,
    pub updates: u64,
    pub min_p: f64,
    pub min_u: f64,
    pub min_increment: u64,
    pub max_increment: u64,
    pub max_nu_per_s: f64,
    pub admitted_rows: u64,
    pub promoted_rows: u64,
    pub samples: Vec<ClockSample>,
    pub travelling: Vec<TravelResidual>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conditional: Option<super::k02::GroupReceipt>,
}
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Clock {
    arm: Arm,
    pub(super) travel: BTreeMap<(u64, Mark), u64>,
    value: u64,
    m: Mobility,
    updates: u64,
    min_p: f64,
    min_u: f64,
    min_increment: u64,
    max_increment: u64,
    max_nu: f64,
    admitted_rows: u64,
    promoted_rows: u64,
    samples: Vec<ClockSample>,
    conditional: Option<super::k02::GroupClock>,
    conditional_scratch: Option<crate::akm3::coupled::Scratch>,
}
impl Clock {
    pub(super) fn new(arm: Arm) -> Self {
        Self {
            arm,
            travel: BTreeMap::new(),
            value: 0,
            m: Mobility { p: 1., u: 1. },
            updates: 0,
            min_p: 1.,
            min_u: 1.,
            min_increment: u64::MAX,
            max_increment: 0,
            max_nu: 0.,
            admitted_rows: 0,
            promoted_rows: 0,
            samples: vec![],
            conditional: None,
            conditional_scratch: None,
        }
    }
    pub(super) fn new_conditional(law: super::k02::Law, mode: super::k02::Promotion) -> Self {
        let mut c = Self::new(Arm::P1Eta8);
        c.conditional = Some(super::k02::GroupClock::new(law, mode));
        c.conditional_scratch = Some(crate::akm3::coupled::Scratch::new(4));
        c
    }
    pub(super) fn probability(&self) -> f64 {
        self.m.p
    }
    fn value_for(&self, m: Mark) -> Result<u64> {
        match &self.conditional {
            Some(c) => Ok(c.clocks[super::k02::group(m)?]),
            None => Ok(self.value),
        }
    }
    pub(super) fn record_take(&mut self, t: u64, m: Mark, n: u64) -> Result<()> {
        if let Some(c) = &mut self.conditional {
            c.taken(t, m, n)?;
        }
        Ok(())
    }
    pub(super) fn check_groups(&self, ready: &BTreeMap<(u64, Mark), u64>) -> Result<()> {
        if let Some(c) = &self.conditional {
            c.check_mass(&self.travel, ready)?;
        }
        Ok(())
    }
    fn advance(&mut self, t: u64, step: u64, occupied: u64, cap: u64, sample: bool) -> Result<()> {
        if cap == 0 || occupied > cap || !matches!(step, 1 | 2 | 4 | 8) {
            return Err("invalid environment".into());
        }
        if let Some(c) = &mut self.conditional {
            c.advance(
                t,
                step,
                occupied,
                cap,
                sample,
                self.conditional_scratch
                    .as_mut()
                    .ok_or("missing conditional scratch")?,
            )?;
            // Legacy scalar clock is not defined for this law. The conditional
            // receipt owns all physical state; no false scalar advancement.
            self.updates += 1;
            self.min_p = self.min_p.min(c.field.p);
            self.max_nu = self.max_nu.max(c.checks.max_nu);
            self.min_increment = 0;
            return Ok(());
        }
        let h = step as f64 / TICKS as f64;
        let phi = occupied as f64 / cap as f64;
        let nu = gap_hazard(phi, self.arm.eta(), 0., self.arm.beta())?;
        let r = Rates {
            alpha: 0.4,
            nu,
            tau: 2.,
            target: 1.,
        };
        let (next, di) = advance_clock(self.m, r, 1., h)?;
        if ![next.p, next.u]
            .iter()
            .all(|x| x.is_finite() && *x >= FLOOR - 1e-12 && *x <= 1. + 1e-12)
            || di < h * FLOOR - 1e-12
            || di > h + 1e-12
            || nu > self.arm.beta() + 1e-12
        {
            return Err("conditional clock invariant".into());
        }
        let increment = (di * S as f64).round() as u64;
        if increment == 0 || increment > step * S / TICKS {
            return Err("nonmonotone or excessive quantized clock".into());
        }
        let after = self.value.checked_add(increment).ok_or("clock overflow")?;
        if sample {
            self.samples.push(ClockSample {
                tick: t,
                pre_occupied: occupied,
                phi,
                nu_per_s: nu,
                p: self.m.p,
                u: self.m.u,
                next_p: next.p,
                next_u: next.u,
                clock_before: self.value,
                increment,
                clock_after: after,
            });
        }
        self.value = after;
        self.m = next;
        self.updates += 1;
        self.min_p = self.min_p.min(next.p);
        self.min_u = self.min_u.min(next.u);
        self.min_increment = self.min_increment.min(increment);
        self.max_increment = self.max_increment.max(increment);
        self.max_nu = self.max_nu.max(nu);
        Ok(())
    }
    pub(super) fn receipt(&self) -> ClockReceipt {
        ClockReceipt {
            arm: self.arm,
            clock: self.value,
            p: self.m.p,
            u: self.m.u,
            updates: self.updates,
            min_p: self.min_p,
            min_u: self.min_u,
            min_increment: self.min_increment,
            max_increment: self.max_increment,
            max_nu_per_s: self.max_nu,
            admitted_rows: self.admitted_rows,
            promoted_rows: self.promoted_rows,
            samples: self.samples.clone(),
            travelling: self
                .travel
                .iter()
                .map(|(&(due_clock, mark), &mass)| TravelResidual {
                    due_clock,
                    mark,
                    mass,
                })
                .collect(),
            conditional: self.conditional.as_ref().map(|c| c.receipt()),
        }
    }
}
#[cfg(test)]
mod clock_tests {
    use super::*;
    #[test]
    fn stationary_vacuum_and_active_bound() {
        let mut c = Clock::new(Arm::P1Vacuum);
        for t in 0..16 {
            c.advance(t, 1, 100, 100, true).unwrap();
        }
        assert_eq!(c.value, S);
        assert_eq!(c.m.p, 1.);
        assert_eq!(c.m.u, 1.);
        let mut c = Clock::new(Arm::P1Eta8);
        for t in 0..1600 {
            c.advance(t, 1, 100, 100, false).unwrap();
        }
        assert!((c.m.p - FLOOR).abs() < 1e-12 && (c.m.u - FLOOR).abs() < 1e-12);
        assert!(c.value < 100 * S && c.value >= 100 * S / 3);
    }
}

/// Admission binds a preferred-speed mark to a clock threshold, not to a
/// forecast physical timestamp. The original integer credit ledger owns mass.
pub(super) fn admit(
    c: &mut Cell,
    rows: &[(Mark, u64)],
    t: u64,
    model: SpeedModel,
    w: &mut Work,
) -> Result<()> {
    let clock = c.clock.as_ref().ok_or("missing dynamic clock")?;
    if model != clock.arm.model() {
        return Err("clock/model identity mismatch".into());
    }
    let mut footprint = 0u64;
    let mut staged = Vec::with_capacity(rows.len());
    for &(m, n) in rows {
        if n == 0 || m.birth > t || m.speed == 0 {
            return Err("invalid admitted mark".into());
        }
        let used = m.footprint()?.checked_mul(n).ok_or("footprint overflow")?;
        footprint = footprint.checked_add(used).ok_or("footprint overflow")?;
        let due = clock
            .value_for(m)?
            .checked_add(threshold(c.length, c.segments, model.speed(m.speed))?)
            .ok_or("clock due overflow")?;
        staged.push((due, m, n));
    }
    if footprint > c.available {
        return Err("admission exceeds matured credit".into());
    }
    let clock = c.clock.as_mut().unwrap();
    c.available -= footprint;
    c.occupied += footprint;
    for (due, m, n) in staged {
        *clock.travel.entry((due, m)).or_default() += n;
        if let Some(k) = &mut clock.conditional {
            k.added(t, m, n, due)?;
        }
        c.mass += n;
        c.birth += m.birth as u128 * n as u128;
        clock.admitted_rows += 1;
    }
    w.calls += 1;
    w.divisions += rows.len() as u64;
    w.output_rows += rows.len() as u64;
    c.check()
}
/// Promote all crossed thresholds at the same physical tick, then use the
/// existing readiness FIFO ordering. No transport mass changes here.
pub(super) fn promote(c: &mut Cell, t: u64) -> Result<()> {
    let Some(clock) = &mut c.clock else {
        return Ok(());
    };
    if let Some(k) = &mut clock.conditional {
        for key in k.crossed(&clock.travel)? {
            let n = clock
                .travel
                .remove(&key)
                .ok_or("conditional index lost row")?;
            *c.ready.entry((t, key.1)).or_default() += n;
            clock.promoted_rows += 1;
        }
        return c.check();
    }
    while let Some((&key, &n)) = clock.travel.first_key_value() {
        if key.0 > clock.value {
            break;
        }
        clock.travel.pop_first();
        *c.ready.entry((t, key.1)).or_default() += n;
        clock.promoted_rows += 1;
    }
    c.check()
}
#[cfg(test)]
mod marked_tests {
    use super::*;
    #[test]
    fn d13_birth_speed_and_credit_promotion() {
        let mut a = Cell::new(100, 1, 1, None).unwrap();
        a.clock = Some(Clock::new(Arm::P1Eta8));
        let mut b = a.clone();
        let mark = |birth, speed| Mark {
            birth,
            route: 0,
            class: 0,
            speed,
        };
        let mut w = Work::default();
        a.admit(
            &[(mark(0, 5), 160), (mark(128, 15), 160)],
            128,
            1,
            SpeedModel::Exact,
            Backend::Direct,
            &mut w,
        )
        .unwrap();
        b.admit(
            &[(mark(128, 5), 160), (mark(0, 15), 160)],
            128,
            1,
            SpeedModel::Exact,
            Backend::Direct,
            &mut w,
        )
        .unwrap();
        a.full_check().unwrap();
        b.full_check().unwrap();
        assert_eq!(a.birth, b.birth);
        assert_eq!(a.mass, b.mass);
        for c in [&mut a, &mut b] {
            promote(c, 128).unwrap();
            assert!(c.ready.is_empty());
            for t in (128..288).step_by(1) {
                let occ = c.occupied;
                let cap = c.cap;
                c.clock
                    .as_mut()
                    .unwrap()
                    .advance(t, 1, occ, cap, false)
                    .unwrap();
                promote(c, t + 1).unwrap();
            }
            c.full_check().unwrap();
        }
        let x = a.take(288, 320, u64::MAX).unwrap();
        let y = b.take(288, 320, u64::MAX).unwrap();
        assert_eq!(x, vec![(mark(128, 15), 160)]);
        assert_eq!(y, vec![(mark(0, 15), 160)]);
        a.full_check().unwrap();
        b.full_check().unwrap();
        assert_eq!(a.inflight, b.inflight);
        assert_eq!(a.occupied, b.occupied);
    }
}

pub(super) fn advance_cell(
    c: &mut Cell,
    t: u64,
    step: u64,
    pre_occupied: u64,
    sample: bool,
) -> Result<()> {
    c.clock
        .as_mut()
        .ok_or("missing clock on dynamic cell")?
        .advance(t, step, pre_occupied, c.cap, sample)
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Case {
    pub arm: Arm,
    pub physical: Physical,
    pub work: Work,
    pub clocks: Vec<ClockReceipt>,
}
pub fn run(geometry: Geometry, step_ticks: u64, segments: u64, arm: Arm) -> Result<Case> {
    let cfg = Config {
        geometry,
        step_ticks,
        segments,
        model: arm.model(),
    };
    let mut r = Run::new(cfg, Backend::Direct)?;
    if arm.dynamic() {
        for c in &mut r.cells {
            c.clock = Some(Clock::new(arm));
        }
    }
    let (physical, work, clocks) = r.finish_with_clocks()?;
    Ok(Case {
        arm,
        physical,
        work,
        clocks,
    })
}
fn equivalent(a: &Physical, b: &Physical) -> bool {
    // Peak row counts are representation-specific. All other physical fields,
    // including every completion and sampled state, must match exactly.
    let mut a = a.clone();
    let mut b = b.clone();
    a.peak_rows = 0;
    b.peak_rows = 0;
    a == b
}
#[cfg(test)]
mod integration_tests {
    use super::*;
    #[test]
    fn vacuum_and_static_have_same_physics_at_shared_boundaries() {
        for g in [Geometry::Pulse, Geometry::Merge] {
            let a = run(g, 8, 1, Arm::P1Vacuum).unwrap();
            let b = run(g, 8, 1, Arm::P3Static).unwrap();
            assert!(equivalent(&a.physical, &b.physical));
            let c = run(g, 8, 1, Arm::P2Vacuum).unwrap();
            let (d, _) = simulate(
                Config {
                    geometry: g,
                    step_ticks: 8,
                    segments: 1,
                    model: SpeedModel::Mean,
                },
                Backend::Direct,
            )
            .unwrap();
            assert!(equivalent(&c.physical, &d));
        }
    }
    #[test]
    fn active_has_separate_marked_measure_and_exact_ledger() {
        let a = run(Geometry::Merge, 8, 1, Arm::P1Eta8).unwrap();
        assert_eq!(a.physical.released, 300 * Q);
        assert_eq!(
            a.physical.released,
            a.physical.completed + a.physical.remaining.iter().map(|x| x.mass).sum::<u64>()
        );
        assert!(a.clocks.iter().any(|x| x.min_u < 0.99));
        assert!(a.clocks.iter().all(|x| x.min_u >= FLOOR - 1e-12));
    }
}

const ARCHIVE_SHA: &str = "22298f9d45c3416da18b10d8ed25cb43563a95912aefbb25a78b34e01be07c7f";

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
fn digest(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw))
}
#[derive(Deserialize)]
struct OldCase {
    status: String,
    physical: Physical,
}
#[derive(Deserialize)]
struct OldLab {
    schema: String,
    case_pairs_reached: usize,
    cases: Vec<OldCase>,
}
fn read_archive(raw: &[u8]) -> Result<OldLab> {
    if digest(raw) != ARCHIVE_SHA {
        return Err("G05 archive identity mismatch".into());
    }
    let a: OldLab = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if a.schema != "metroflow_akm2_g05_v0"
        || a.case_pairs_reached != 96
        || a.cases.len() != 96
        || a.cases.iter().any(|x| x.status != "EXECUTED_FOR_RESEARCH")
    {
        return Err("G05 reference scope mismatch".into());
    }
    Ok(a)
}
pub fn execute(archive: &[u8]) -> Result<Value> {
    let old = read_archive(archive)?;
    let mut rows = vec![];
    let mut parity_count = 0;
    let mut parity_failures = 0;
    for geometry in [Geometry::Pulse, Geometry::Merge] {
        for step_ticks in [8, 4, 2, 1] {
            for segments in [1, 2, 4] {
                for arm in ARMS {
                    let config = Config {
                        geometry,
                        step_ticks,
                        segments,
                        model: arm.model(),
                    };
                    match run(geometry, step_ticks, segments, arm) {
                        Ok(c) => {
                            let parity =
                                if matches!(arm, Arm::P3Static | Arm::P1Vacuum | Arm::P2Vacuum) {
                                    let matches: Vec<_> = old
                                        .cases
                                        .iter()
                                        .filter(|x| x.physical.config == config)
                                        .collect();
                                    if matches.len() != 1 {
                                        return Err("ambiguous old case".into());
                                    }
                                    let same = equivalent(&matches[0].physical, &c.physical);
                                    parity_count += 1;
                                    parity_failures += usize::from(!same);
                                    Some(same)
                                } else {
                                    None
                                };
                            let p = &c.physical;
                            let full_mean =
                                (p.completed == p.released && p.completed > 0).then(|| {
                                    p.completed_age_tick_quanta as f64
                                        / (p.completed * TICKS) as f64
                                });
                            let conditional_mean = (p.completed > 0).then(|| {
                                p.completed_age_tick_quanta as f64 / (p.completed * TICKS) as f64
                            });
                            rows.push(json!({"status":"EXECUTED_FOR_RESEARCH","arm":arm,"config":config,"old_g05_physical_parity":parity,
                    "full_mean_age_s":full_mean,"conditional_mean_age_s":conditional_mean,"case":c}));
                        }
                        Err(e) => rows
                            .push(json!({"status":"BLOCKED","arm":arm,"config":config,"error":e})),
                    }
                }
            }
        }
    }
    let reached = rows
        .iter()
        .filter(|x| x["status"] == "EXECUTED_FOR_RESEARCH")
        .count();
    Ok(
        json!({"schema":"metroflow_akm2_g08_v0","model_identity":"akm2-g08-matched-conditional-marked-clock-v0",
        "scope":"matched G05 boundary physics; conditional preferred-speed marked clock versus mean and static calendar; no dynamic leader closure, original city or release",
        "status":if reached==168&&parity_count==72&&parity_failures==0{"EXECUTED_FOR_RESEARCH"}else{"PARTIAL_RESEARCH"},
        "reached":reached,"reference_sha256":ARCHIVE_SHA,"reference_parity_count":parity_count,"reference_parity_failures":parity_failures,
        "clock_units_per_s":S,"quanta_per_vehicle":Q,"ticks_per_second":TICKS,
        "cases":rows,"original_transport_ticks":0,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}

#[cfg(test)]
mod scientific_tests {
    use super::*;
    #[test]
    fn all_vacuum_pulse_arrivals_match_analytic_lattice_and_birth() {
        for j in [8, 4, 2, 1] {
            for k in [1, 2, 4] {
                let p = run(Geometry::Pulse, j, k, Arm::P1Vacuum).unwrap();
                assert_eq!(p.physical.released, p.physical.completed);
                for x in &p.physical.completions {
                    assert_eq!(
                        x.tick - x.mark.birth,
                        delay(100 * TICKS, k * j, x.mark.speed).unwrap() * k * j
                    );
                }
                let m = run(Geometry::Pulse, j, k, Arm::P2Vacuum).unwrap();
                for x in &m.physical.completions {
                    assert_eq!(
                        x.tick - x.mark.birth,
                        delay(100 * TICKS, k * j, 10).unwrap() * k * j
                    );
                }
            }
        }
    }
    #[test]
    fn full_clock_sample_and_invariant_at_positive_occupancy() {
        let p = run(Geometry::Merge, 8, 1, Arm::P1Eta8).unwrap();
        assert!(p
            .clocks
            .iter()
            .all(|c| c.updates == p.physical.checked_ticks));
        assert!(p
            .clocks
            .iter()
            .all(|c| c.min_increment >= S / 6 - 1 && c.max_increment <= S / 2));
        for c in p.clocks {
            assert!(c
                .samples
                .windows(2)
                .all(|w| w[0].clock_after <= w[1].clock_before));
            for a in c.samples {
                assert_eq!(a.clock_before + a.increment, a.clock_after);
            }
        }
    }
    #[test]
    fn refuse_wrong_reference_source() {
        assert!(execute(b"{}").is_err());
    }
}

fn witness(arm: Arm) -> Result<Value> {
    if !arm.dynamic() {
        return Err("dynamic witness only".into());
    }
    let mut rows = vec![];
    for fast_birth in [0, 128] {
        let mut c = Cell::new(100, 1, 1, None)?;
        c.clock = Some(Clock::new(arm));
        let mark = |birth, speed| Mark {
            birth,
            route: 0,
            class: 0,
            speed,
        };
        let mut w = Work::default();
        c.admit(
            &[
                (mark(128 - fast_birth, 5), 160),
                (mark(fast_birth, 15), 160),
            ],
            128,
            1,
            arm.model(),
            Backend::Direct,
            &mut w,
        )?;
        c.full_check()?;
        for t in 128..288 {
            let occ = c.occupied;
            let cap = c.cap;
            c.clock.as_mut().unwrap().advance(t, 1, occ, cap, false)?;
            promote(&mut c, t + 1)?;
        }
        let exit = c.take(288, 320, u64::MAX)?;
        c.full_check()?;
        let mass = exit.iter().map(|x| x.1).sum::<u64>();
        let birth = exit.iter().map(|(m, n)| m.birth * n).sum::<u64>();
        rows.push(json!({"fast_birth_ticks":fast_birth,"exited_mass_quanta":mass,"exited_birth_tick_quanta":birth,
            "exited_personless_vehicle_mass":mass as f64/Q as f64,"birth_moment_veh_s":birth as f64/(Q*TICKS) as f64,"exited":exit}));
    }
    Ok(json!({"arm":arm,"admission_tick":128,"check_tick":288,"rows":rows}))
}
fn full_mean(p: &Physical) -> Option<f64> {
    (p.released > 0 && p.completed == p.released)
        .then(|| p.completed_age_tick_quanta as f64 / (p.completed * TICKS) as f64)
}
fn compare(kind: &str, a: &Case, b: &Case) -> Value {
    let x = &a.physical;
    let y = &b.physical;
    json!({"kind":kind,
        "reference":{"arm":a.arm,"config":x.config},
        "comparison":{"arm":b.arm,"config":y.config},
        "released_quanta":x.released,"reference_completed_quanta":x.completed,"comparison_completed_quanta":y.completed,
        "reference_full_mean_s":full_mean(x),"comparison_full_mean_s":full_mean(y),
        "arrival_w1_s":arrival_w1(x,y),"marked_w1_s":marked_w1(x,y)})
}
pub fn summarize(raw: &[u8]) -> Result<Value> {
    let d: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    if d["schema"] != "metroflow_akm2_g08_v0"
        || d["model_identity"] != "akm2-g08-matched-conditional-marked-clock-v0"
        || d["status"] != "EXECUTED_FOR_RESEARCH"
        || d["reached"] != 168
        || d["reference_parity_count"] != 72
        || d["reference_parity_failures"] != 0
        || d["reference_sha256"] != ARCHIVE_SHA
    {
        return Err("summary requires matched matrix".into());
    }
    let cases = d["cases"]
        .as_array()
        .ok_or("missing cases")?
        .iter()
        .map(|r| serde_json::from_value::<Case>(r["case"].clone()).map_err(|e| e.to_string()))
        .collect::<Result<Vec<_>>>()?;
    let lookup = |g, k, j, a| -> Result<&Case> {
        let x: Vec<_> = cases
            .iter()
            .filter(|r| {
                r.arm == a
                    && r.physical.config.geometry == g
                    && r.physical.config.segments == k
                    && r.physical.config.step_ticks == j
            })
            .collect();
        if x.len() != 1 {
            return Err("missing or ambiguous scientific case".into());
        }
        Ok(x[0])
    };
    let mut physical = vec![];
    let mut time = vec![];
    let mut space = vec![];
    for g in [Geometry::Pulse, Geometry::Merge] {
        for k in [1, 2, 4] {
            for j in [8, 4, 2, 1] {
                let p = lookup(g, k, j, Arm::P1Eta8)?;
                for (label, arm) in [
                    ("active_vs_static", Arm::P3Static),
                    ("marked_vs_mean", Arm::P2Eta8),
                    ("gap_shape_p1", Arm::P1Eta0),
                ] {
                    physical.push(compare(label, p, lookup(g, k, j, arm)?));
                }
                physical.push(compare(
                    "gap_shape_p2",
                    lookup(g, k, j, Arm::P2Eta8)?,
                    lookup(g, k, j, Arm::P2Eta0)?,
                ));
            }
            for a in ARMS {
                let r = lookup(g, k, 1, a)?;
                for j in [8, 4, 2] {
                    time.push(compare("time", r, lookup(g, k, j, a)?));
                }
            }
        }
        for j in [8, 4, 2, 1] {
            for a in ARMS {
                let r = lookup(g, 4, j, a)?;
                for k in [1, 2] {
                    space.push(compare("space", r, lookup(g, k, j, a)?));
                }
            }
        }
    }
    let f = lookup(Geometry::Merge, 1, 1, Arm::P1Eta8)?;
    let adjacent = marked_w1(
        &f.physical,
        &lookup(Geometry::Merge, 1, 2, Arm::P1Eta8)?.physical,
    );
    let active = marked_w1(
        &f.physical,
        &lookup(Geometry::Merge, 1, 1, Arm::P3Static)?.physical,
    );
    let marked = marked_w1(
        &f.physical,
        &lookup(Geometry::Merge, 1, 1, Arm::P2Eta8)?.physical,
    );
    let separated = match (adjacent, active, marked) {
        (Some(e), Some(a), Some(m)) => a > e && m > e,
        _ => false,
    };
    let wp = witness(Arm::P1Eta8)?;
    let wm = witness(Arm::P2Eta8)?;
    let mark_check = wp["rows"][0]["exited_mass_quanta"] == 160
        && wp["rows"][1]["exited_mass_quanta"] == 160
        && wp["rows"][0]["birth_moment_veh_s"] == 0.
        && wp["rows"][1]["birth_moment_veh_s"] == 4.
        && wm["rows"][0]["exited_birth_tick_quanta"] == wm["rows"][1]["exited_birth_tick_quanta"];
    let positive = cases
        .iter()
        .flat_map(|x| &x.clocks)
        .all(|x| x.min_u >= FLOOR - 1e-12 && x.min_p >= FLOOR - 1e-12 && x.min_increment > 0);
    let active_response = f.clocks.iter().any(|x| x.min_u < 1. && x.max_nu_per_s > 0.);
    let selected = if positive && active_response && mark_check && separated {
        "P1"
    } else {
        "NONE"
    };
    let mut rows = vec![];
    for c in &cases {
        let p = &c.physical;
        rows.push(json!({"arm":c.arm,"config":p.config,"released_quanta":p.released,"completed_quanta":p.completed,
            "pending_quanta":p.samples.last().ok_or("missing sample")?.pending,"resident_quanta":p.samples.last().unwrap().resident,
            "full_mean_s":full_mean(p),"conditional_mean_s":(p.completed>0).then(||p.completed_age_tick_quanta as f64/(p.completed*TICKS) as f64),
            "peak_rows":p.peak_rows,"max_occupied":p.max_occupied,"checked_ticks":p.checked_ticks,
            "clock_updates":c.clocks.iter().map(|x|x.updates).sum::<u64>(),
            "threshold_divisions":c.work.divisions,"promoted_rows":c.clocks.iter().map(|x|x.promoted_rows).sum::<u64>(),
            "min_u":c.clocks.iter().map(|x|x.min_u).reduce(f64::min),"max_nu_per_s":c.clocks.iter().map(|x|x.max_nu_per_s).reduce(f64::max)}));
    }
    let drained = cases
        .iter()
        .filter(|c| c.physical.released == c.physical.completed)
        .count();
    Ok(
        json!({"schema":"metroflow_akm2_g08_summary_v0","source_sha256":digest(raw),"reference_sha256":ARCHIVE_SHA,
        "scope":"local matched scientific comparison, no common continuum spatial limit or original-city/release admission",
        "case_count":cases.len(),"drained_count":drained,"reference_parity_count":72,
        "physical_comparisons":physical,"time_comparisons":time,"space_comparisons":space,
        "cases":rows,"checked_ticks":cases.iter().map(|c|c.physical.checked_ticks).sum::<u64>(),
        "clock_updates":cases.iter().flat_map(|c|&c.clocks).map(|c|c.updates).sum::<u64>(),
        "witness_p1":wp,"witness_p2":wm,
        "precommitted_discriminator":{"merge_k":1,"fine_step_ticks":1,"adjacent_step_ticks":2,
            "p1_adjacent_marked_w1_s":adjacent,"p1_vs_p3_marked_w1_s":active,"p1_vs_p2_marked_w1_s":marked,
            "positive_clock":positive,"active_response":active_response,"d13_mark_check":mark_check,"effects_exceed_adjacent_difference":separated},
        "proposed_candidate":selected,
        "candidate_identity":if selected=="P1"{Some("akm2-p1-conditional-marked-clock-eta8-v0")}else{None},
        "candidate_scope":"positive preferred-speed/birth/class/route marks, shared gap-conditioned mobility, G05 delayed credit; not full P1 leader dynamics or physical continuous speed at cell boundary",
        "known_negative_evidence":["G04 ordered local joint law insufficient without leader order","D13 birth-speed loss in mean closure",
            "G05 spatial ladder no common PDE limit","G05 certified backend not consistent speedup","G06 original service shortage independent","G07 same slow stock under tested policies"],
        "original_v03":"BLOCKED_UNCHANGED"}),
    )
}
