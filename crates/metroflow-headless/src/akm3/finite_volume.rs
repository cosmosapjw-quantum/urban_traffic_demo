//! K04: a separate first-order homogeneous occupancy law.
use crate::marked_transport::Result;
use serde::{Deserialize, Serialize};
pub const V: f64 = 10.;
pub const W: f64 = 5.;
pub const CAP: f64 = 10. / 3.;
pub const RANK_PER_M: u64 = 1920;
pub const MASS_PER_VEH: u64 = 76800;
pub const BASE_TICKS: u64 = 32;
pub fn flux(l: f64, r: f64) -> f64 {
    (V * l).min(CAP).min(W * (1. - r))
}
#[cfg(test)]
mod flux_tests {
    use super::*;
    #[test]
    fn flux_distinguishes_free_and_receiving() {
        assert_eq!(flux(0.2, 0.1), 2.);
        assert!((flux(0.8, 0.8) - 1.).abs() < 1e-14);
        assert_eq!(flux(1., 0.), CAP);
        assert_eq!(flux(1., 1.), 0.);
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct FvRun {
    pub name: String,
    pub cells: usize,
    pub step_ticks: u64,
    pub left: f64,
    pub right: f64,
    pub shock_speed_mps: f64,
    pub exact_front_m: f64,
    pub inferred_front_m: f64,
    pub density: Vec<f64>,
    pub exact_average: Vec<f64>,
    pub l1_profile_m: f64,
    pub l1_cell_average_m: f64,
    pub mass_error_m: f64,
    pub min_density: f64,
    pub max_density: f64,
    pub cfl: f64,
}
pub fn riemann(name: &str, cells: usize, step: u64) -> Result<FvRun> {
    if ![1, 2, 4, 8].contains(&cells) || ![1, 2, 4].contains(&step) {
        return Err("unregistered FV grid".into());
    }
    let (left, right) = match name {
        "free" => (0.1, 0.2),
        "congested" => (0.6, 0.8),
        "shock" => (0.2, 0.8),
        _ => return Err("unknown Riemann case".into()),
    };
    let dx = 160. / cells as f64;
    let dt = step as f64 / BASE_TICKS as f64;
    let cfl = V.max(W) * dt / dx;
    if cfl > 1. {
        return Err("CFL violation".into());
    }
    let average = |i: usize, x: f64| {
        let z = (x - i as f64 * dx).clamp(0., dx) / dx;
        z * left + (1. - z) * right
    };
    let mut rho: Vec<f64> = (0..cells).map(|i| average(i, 80.)).collect();
    let mass0 = rho.iter().sum::<f64>() * dx;
    let mut net = 0.;
    let mut min = rho.iter().copied().fold(f64::INFINITY, f64::min);
    let mut max = rho.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut faces = vec![0.; cells + 1];
    let mut next = vec![0.; cells];
    for _ in 0..(4 * BASE_TICKS / step) {
        faces[0] = flux(left, rho[0]);
        faces[cells] = flux(rho[cells - 1], right);
        for i in 1..cells {
            faces[i] = flux(rho[i - 1], rho[i]);
        }
        for i in 0..cells {
            next[i] = rho[i] + dt / dx * (faces[i] - faces[i + 1]);
            if !(0. ..=1.).contains(&next[i]) {
                return Err("FV cone".into());
            }
            min = min.min(next[i]);
            max = max.max(next[i]);
        }
        net += dt * (faces[0] - faces[cells]);
        std::mem::swap(&mut rho, &mut next);
    }
    let speed = (flux(right, right) - flux(left, left)) / (right - left);
    let x = 80. + 4. * speed;
    let reference: Vec<_> = (0..cells).map(|i| average(i, x)).collect();
    let mut l1 = 0.;
    let mut avg = 0.;
    for i in 0..cells {
        let l = (x - i as f64 * dx).clamp(0., dx);
        l1 += l * (rho[i] - left).abs() + (dx - l) * (rho[i] - right).abs();
        avg += dx * (rho[i] - reference[i]).abs();
    }
    let mass = rho.iter().sum::<f64>() * dx;
    Ok(FvRun {
        name: name.into(),
        cells,
        step_ticks: step,
        left,
        right,
        shock_speed_mps: speed,
        exact_front_m: x,
        inferred_front_m: (160. * right - mass) / (right - left),
        density: rho,
        exact_average: reference,
        l1_profile_m: l1,
        l1_cell_average_m: avg,
        mass_error_m: (mass - mass0 - net).abs(),
        min_density: min,
        max_density: max,
        cfl,
    })
}
#[cfg(test)]
mod fv_tests {
    use super::*;
    #[test]
    fn bounded_and_conservative_fv() {
        for n in ["free", "congested", "shock"] {
            for k in [1, 2, 4, 8] {
                for dt in [1, 2, 4] {
                    let r = riemann(n, k, dt).unwrap();
                    assert!(r.mass_error_m < 1e-10 && r.cfl <= 1.);
                    assert!(r.min_density >= 0. && r.max_density <= 1.);
                }
            }
        }
    }
}

/// Endpoint cumulative totals in exact rank quanta. Index is step end n.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Totals {
    pub a: u64,
    pub b: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistoryMode {
    Full,
    Ring,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Delay {
    pub f: usize,
    pub b: usize,
    pub k: u64,
    pub c: u64,
    hist: Vec<Totals>,
    mode: HistoryMode,
    n: usize,
    pub now: Totals,
}
impl Delay {
    pub fn new(
        length: u64,
        segments: usize,
        step: u64,
        horizon: usize,
        mode: HistoryMode,
    ) -> Result<Self> {
        if ![1, 2, 4, 8].contains(&segments)
            || ![1, 2, 4].contains(&step)
            || length == 0
            || length > 100000
            || horizon > 1000000
        {
            return Err("unsupported delay geometry".into());
        }
        let num = length * BASE_TICKS;
        let fd = 10 * step * segments as u64;
        let bd = 5 * step * segments as u64;
        if num % fd != 0 || num % bd != 0 || length * RANK_PER_M % segments as u64 != 0 {
            return Err("nonaligned spatial/time delay".into());
        }
        let f = (num / fd) as usize;
        let b = (num / bd) as usize;
        let k = length * RANK_PER_M / segments as u64;
        let c = 200 * step;
        if f == 0 || b == 0 || k != c * (f + b) as u64 {
            return Err("invalid triangle delay identity".into());
        }
        let slots = match mode {
            HistoryMode::Full => horizon + 1,
            HistoryMode::Ring => f.max(b) + 1,
        };
        Ok(Self {
            f,
            b,
            k,
            c,
            hist: vec![Totals::default(); slots],
            mode,
            n: 0,
            now: Totals::default(),
        })
    }
    pub(crate) fn from_rank_law(law: RankLaw) -> Result<Self> {
        law.check()?;
        Ok(Self {
            f: law.f,
            b: law.b,
            k: law.k,
            c: law.c,
            hist: vec![Totals::default(); law.f.max(law.b) + 1],
            mode: HistoryMode::Ring,
            n: 0,
            now: Totals::default(),
        })
    }
    fn at(&self, t: usize, delay: usize) -> Result<Totals> {
        if t <= delay {
            return Ok(Totals::default());
        }
        let j = t - delay;
        if j > self.n || self.n - j >= self.hist.len() {
            return Err("history out of range".into());
        }
        Ok(self.hist[j % self.hist.len()])
    }
    pub(crate) fn budget_operands(&self) -> Result<[u64; 5]> {
        let t = self.n + 1;
        Ok([
            self.at(t, self.f)?.a,
            self.now.b,
            self.k
                .checked_add(self.at(t, self.b)?.b)
                .ok_or("budget storage overflow")?,
            self.now.a,
            self.c,
        ])
    }
    pub fn budgets(&self) -> Result<(u64, u64)> {
        let t = self.n + 1;
        let d = self
            .at(t, self.f)?
            .a
            .checked_sub(self.now.b)
            .ok_or("negative eligibility")?;
        let s = self
            .k
            .checked_add(self.at(t, self.b)?.b)
            .and_then(|x| x.checked_sub(self.now.a))
            .ok_or("negative vacancy")?;
        Ok((self.c.min(d), self.c.min(s)))
    }
    pub fn commit(&mut self, enter: u64, leave: u64) -> Result<()> {
        let budget = self.budgets()?;
        self.commit_from_old_budget(enter, leave, budget)
    }
    /// Internal only: budget must be obtained from this exact unchanged Delay
    /// at the current step, before any queue proposal or incident restriction.
    pub(crate) fn commit_from_old_budget(
        &mut self,
        enter: u64,
        leave: u64,
        budget: (u64, u64),
    ) -> Result<()> {
        let (d, s) = budget;
        if enter > s || leave > d {
            return Err("violated old-state budgets".into());
        }
        let a = self.now.a.checked_add(enter).ok_or("A overflow")?;
        let b = self.now.b.checked_add(leave).ok_or("B overflow")?;
        if b > a || a - b > self.k {
            return Err("rank cone".into());
        }
        self.n += 1;
        if self.mode == HistoryMode::Full && self.n >= self.hist.len() {
            return Err("full history horizon".into());
        }
        let i = self.n % self.hist.len();
        self.now = Totals { a, b };
        self.hist[i] = self.now;
        Ok(())
    }

    /// Validate a decoded bounded history against the fixed K04 geometry.
    /// This checks structural and local recurrence constraints, not authenticity.
    pub fn validate_ring(
        &self,
        length: u64,
        segments: usize,
        step: u64,
        horizon: usize,
        n: usize,
    ) -> Result<()> {
        let expected = Self::new(length, segments, step, horizon, HistoryMode::Ring)?;
        self.validate_rank_law(
            RankLaw {
                f: expected.f,
                b: expected.b,
                k: expected.k,
                c: expected.c,
            },
            horizon,
            n,
        )
    }
    pub(crate) fn validate_rank_law(&self, law: RankLaw, horizon: usize, n: usize) -> Result<()> {
        law.check()?;
        let expected = law;
        if self.mode != HistoryMode::Ring
            || self.f != expected.f
            || self.b != expected.b
            || self.k != expected.k
            || self.c != expected.c
            || self.n != n
            || n > horizon
            || self.hist.len() != expected.f.max(expected.b) + 1
            || self.hist[n % self.hist.len()] != self.now
        {
            return Err("delay checkpoint geometry or clock mismatch".into());
        }
        let start = n.saturating_sub(self.hist.len() - 1);
        let mut previous: Option<Totals> = None;
        for j in start..=n {
            let x = self.hist[j % self.hist.len()];
            if x.a < x.b || x.a - x.b > self.k || (j == 0 && x != Totals::default()) {
                return Err("delay checkpoint cone".into());
            }
            if let Some(p) = previous {
                if x.a < p.a || x.b < p.b || x.a - p.a > self.c || x.b - p.b > self.c {
                    return Err("delay checkpoint increments".into());
                }
            }
            previous = Some(x);
        }
        if n < self.hist.len() - 1 && self.hist[n + 1..].iter().any(|x| *x != Totals::default()) {
            return Err("delay checkpoint unused slots".into());
        }
        self.budgets()?;
        Ok(())
    }
    /// Exact zero-flux advance of a validated empty ring; no future event may
    /// introduce rank during the interval. Full history is not supported here.
    pub(crate) fn advance_empty(&mut self, steps: usize) -> Result<()> {
        if self.mode != HistoryMode::Ring || self.occupied() != 0 || self.budgets()?.0 != 0 {
            return Err("empty ring advance precondition".into());
        }
        let end = self.n.checked_add(steps).ok_or("ring clock overflow")?;
        let len = self.hist.len();
        if steps >= len {
            self.hist.fill(self.now);
        } else {
            for j in 1..=steps {
                self.hist[(self.n + j) % len] = self.now;
            }
        }
        self.n = end;
        Ok(())
    }
    pub fn occupied(&self) -> u64 {
        self.now.a - self.now.b
    }
    pub fn eligible(&self) -> Result<u64> {
        self.at(self.n, self.f)?
            .a
            .checked_sub(self.now.b)
            .ok_or("negative front".into())
    }
    pub fn vacancy(&self) -> Result<u64> {
        self.k
            .checked_add(self.at(self.n, self.b)?.b)
            .and_then(|x| x.checked_sub(self.now.a))
            .ok_or("negative matured vacancy".into())
    }
    pub fn slots(&self) -> usize {
        self.hist.capacity()
    }
}
#[cfg(test)]
mod delay_tests {
    use super::*;
    #[test]
    fn full_storage_does_not_destroy_ready_front() {
        let mut d = Delay::new(10, 1, 4, 100, HistoryMode::Ring).unwrap();
        for _ in 0..100 {
            let (_, s) = d.budgets().unwrap();
            d.commit(s, 0).unwrap();
        }
        assert_eq!(d.occupied(), d.k);
        let (s, r) = d.budgets().unwrap();
        assert_eq!(s, d.c);
        assert_eq!(r, 0);
        d.commit(0, s).unwrap();
        assert_eq!(d.occupied(), d.k - s);
    }
    #[test]
    fn reject_non_aligned_geometry() {
        assert!(Delay::new(150, 8, 8, 100, HistoryMode::Ring).is_err());
        assert!(Delay::new(101, 8, 4, 100, HistoryMode::Ring).is_err());
        assert!(Delay::new(150, 8, 4, 100, HistoryMode::Ring).is_ok());
    }
}
#[cfg(test)]
mod composition_tests {
    use super::*;
    fn chain(k: usize, step: u64, mode: HistoryMode) -> Vec<(u64, u64)> {
        let horizon = 1600;
        let mut d = (0..k)
            .map(|_| Delay::new(100, k, step, horizon, mode).unwrap())
            .collect::<Vec<_>>();
        let mut result = vec![];
        for t in 0..horizon {
            let b = d.iter().map(|x| x.budgets().unwrap()).collect::<Vec<_>>();
            let mut f = vec![0; k + 1];
            f[0] = b[0].1.min(if t % 17 < 13 { 800 } else { 0 });
            for i in 1..k {
                f[i] = b[i - 1].0.min(b[i].1);
            }
            f[k] = b[k - 1]
                .0
                .min(if (200..900).contains(&t) { 0 } else { 800 });
            for i in 0..k {
                d[i].commit(f[i], f[i + 1]).unwrap();
            }
            result.push((d[0].now.a, d[k - 1].now.b));
        }
        result
    }
    #[test]
    fn homogeneous_partition_is_exact_even_during_spillback() {
        for step in [1, 2, 4] {
            let a = chain(1, step, HistoryMode::Full);
            for k in [1, 2, 4, 8] {
                assert_eq!(a, chain(k, step, HistoryMode::Ring));
            }
        }
    }
}

#[cfg(test)]
mod checkpoint_tests {
    use super::*;
    #[test]
    fn ring_checkpoint_roundtrip_and_reject_corruption() {
        let mut d = Delay::new(10, 1, 4, 100, HistoryMode::Ring).unwrap();
        for _ in 0..40 {
            let (a, b) = d.budgets().unwrap();
            d.commit(b, a).unwrap();
        }
        let j = serde_json::to_vec(&d).unwrap();
        let restored: Delay = serde_json::from_slice(&j).unwrap();
        restored.validate_ring(10, 1, 4, 100, 40).unwrap();
        assert_eq!(d, restored);
        let mut invalid = restored.clone();
        invalid.now.a += 1;
        assert!(invalid.validate_ring(10, 1, 4, 100, 40).is_err());
        assert!(restored.validate_ring(20, 1, 4, 100, 40).is_err());
    }
}

#[cfg(test)]
mod bulk_empty_tests {
    use super::*;
    #[test]
    fn bulk_empty_preserves_exact_ring_after_actual_flow() {
        let mut d = Delay::new(20, 1, 4, 10000, HistoryMode::Ring).unwrap();
        d.commit(100, 0).unwrap();
        assert!(d.advance_empty(20).is_err());
        while d.occupied() > 0 {
            let (send, _) = d.budgets().unwrap();
            d.commit(0, send).unwrap();
        }
        // Empty, but delayed receiving vacancy is not yet mature.
        assert!(d.vacancy().unwrap() < d.k);
        for advance in [0usize, 1, 2, 17, 32, 33, 100, 1000] {
            let mut a = d.clone();
            let mut b = d.clone();
            for _ in 0..advance {
                a.commit(0, 0).unwrap();
            }
            b.advance_empty(advance).unwrap();
            assert_eq!(a, b, "jump {advance}");
            assert_eq!(a.budgets().unwrap(), b.budgets().unwrap());
        }
    }
}

/// Explicit heterogeneous triangular rank projection, distinct from K04's
/// aligned homogeneous law. All quantities refer to the chosen integer lattice.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct RankLaw {
    pub f: usize,
    pub b: usize,
    pub c: u64,
    pub k: u64,
}
impl RankLaw {
    pub fn project(row: &[f64; 6], step: u64, rank_per_m: u64) -> Result<Self> {
        if ![1, 2, 4].contains(&step)
            || rank_per_m == 0
            || row
                .iter()
                .any(|x| !x.is_finite() || *x <= 0. || *x > 100000.)
        {
            return Err("heterogeneous law domain".into());
        }
        // Exact rational arithmetic on the binary64 source numbers. Avoid
        // accidental upward rounding of a capacity/storage floor.
        fn dyadic(x: f64) -> Result<(u128, u128)> {
            let bits = x.to_bits();
            let exp = ((bits >> 52) & 2047) as i32 - 1023 - 52;
            let mant = (bits & ((1u64 << 52) - 1)) | (1u64 << 52);
            if !(-80..=0).contains(&exp) {
                return Err("projection dyadic range".into());
            }
            Ok((mant as u128, 1u128 << (-exp)))
        }
        let mul = |a: u128, b: u128| {
            a.checked_mul(b)
                .ok_or_else(|| "projection arithmetic outside bounded domain".to_owned())
        };
        let (ln, ld) = dyadic(row[0])?;
        let (vn, vd) = dyadic(row[1])?;
        let f = mul(mul(ln, vd)?, BASE_TICKS as u128)?.div_ceil(mul(mul(ld, vn)?, step as u128)?);
        let b = mul(ln, BASE_TICKS as u128)?.div_ceil(mul(mul(ld, 5)?, step as u128)?);
        if f == 0 || b == 0 || f.max(b) > 100000 {
            return Err("projected delay outside bounded rank domain".into());
        }
        let (cn, cd) = dyadic(row[2].min(row[3]))?;
        let (kn, kd) = dyadic(row[4])?;
        let c = (mul(mul(mul(cn, 5)?, step as u128)?, rank_per_m as u128)?
            / mul(cd, BASE_TICKS as u128)?)
        .min(mul(kn, rank_per_m as u128)? / kd / (f + b));
        let k = mul(c, f + b)?;
        if c == 0 || k > u64::MAX as u128 {
            return Err("projected law outside bounded rank domain".into());
        }
        Ok(Self {
            f: f as usize,
            b: b as usize,
            c: c as u64,
            k: k as u64,
        })
    }
    pub(crate) fn check(self) -> Result<()> {
        if self.f == 0
            || self.b == 0
            || self.f.max(self.b) > 100000
            || self.c == 0
            || self.c.checked_mul((self.f + self.b) as u64) != Some(self.k)
        {
            return Err("invalid weighted triangular law".into());
        }
        Ok(())
    }
}
#[cfg(test)]
mod weighted_law_tests {
    use super::*;
    #[test]
    fn extreme_dyadic_projection_is_error_not_panic() {
        let result = std::panic::catch_unwind(|| {
            RankLaw::project(&[100., 2f64.powi(-28), 1., 1., 100., 1.], 4, 16_000_000_000)
        });
        assert!(result.is_ok_and(|r| r.is_err()));
    }
    #[test]
    fn exact_projection_respects_storage_and_travel_bound() {
        let law = RankLaw::project(&[123.5, 10., 0.5, 0.5, 247., 1.], 4, 16_000_000_000).unwrap();
        assert_eq!((law.f, law.b), (99, 198));
        assert_eq!(law.c, 5_000_000_000);
        assert_eq!(law.k, 1_485_000_000_000);
        assert!(RankLaw::project(&[0., 10., 1., 1., 100., 1.], 4, 16_000_000_000).is_err());
    }
}
