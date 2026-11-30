//! Independent native port of the frozen K04 finite exact Python oracle.
//!
//! This module does not import the marked K04 solver. It reconstructs all
//! simultaneous cumulative histories, validates every lane/time/link, and
//! compares full external histories of three aligned subdivisions. Finite
//! coverage does not prove the general composition theorem.
use rayon::prelude::*;
use serde_json::{json, Value};

const LANES: usize = 8;
const TIMES: usize = 31;
const BATCHES: usize = 4096 / LANES;
const CAP: i32 = 2;

#[derive(Clone, Copy)]
struct Spec {
    k: usize,
    f: [usize; 3],
    b: [usize; 3],
}
impl Spec {
    fn storage(self, i: usize) -> i32 {
        CAP * (self.f[i] + self.b[i]) as i32
    }
}
const SPECS: [Spec; 3] = [
    Spec {
        k: 1,
        f: [3, 0, 0],
        b: [6, 0, 0],
    },
    Spec {
        k: 2,
        f: [1, 2, 0],
        b: [2, 4, 0],
    },
    Spec {
        k: 3,
        f: [1, 1, 1],
        b: [2, 2, 2],
    },
];

/// Structure-of-arrays full histories: boundary, time, independent calendar.
#[derive(Debug, PartialEq, Eq)]
struct History([[[i32; LANES]; TIMES]; 4]);
fn calendars(batch: usize) -> ([u8; LANES], [u8; LANES]) {
    let mut a = [0; LANES];
    let mut b = [0; LANES];
    for lane in 0..LANES {
        let index = batch * LANES + lane;
        a[lane] = (index / 64) as u8;
        b[lane] = (index % 64) as u8;
    }
    (a, b)
}
fn at(h: &History, i: usize, t: isize, lane: usize) -> i32 {
    if t <= 0 {
        0
    } else {
        h.0[i][t as usize][lane]
    }
}
fn wave(calendar: u8, t: usize) -> i32 {
    CAP * i32::from((calendar >> ((t - 1) % 6)) & 1)
}
fn simulate_scalar(spec: Spec, a: [u8; LANES], b: [u8; LANES]) -> History {
    let mut h = History([[[0; LANES]; TIMES]; 4]);
    for t in 1..TIMES {
        let mut z = [[0; LANES]; 4];
        for lane in 0..LANES {
            z[0][lane] = CAP.min(wave(a[lane], t)).min(
                spec.storage(0)
                    + (at(&h, 1, t as isize - spec.b[0] as isize, lane) - h.0[0][t - 1][lane]),
            );
            for i in 1..spec.k {
                z[i][lane] = CAP
                    .min(
                        at(&h, i - 1, t as isize - spec.f[i - 1] as isize, lane)
                            - h.0[i][t - 1][lane],
                    )
                    .min(
                        spec.storage(i)
                            + (at(&h, i + 1, t as isize - spec.b[i] as isize, lane)
                                - h.0[i][t - 1][lane]),
                    );
            }
            z[spec.k][lane] = CAP.min(wave(b[lane], t)).min(
                at(
                    &h,
                    spec.k - 1,
                    t as isize - spec.f[spec.k - 1] as isize,
                    lane,
                ) - h.0[spec.k][t - 1][lane],
            );
        }
        // All proposals are complete before any state is committed.
        for (i, proposal) in z.iter().enumerate().take(spec.k + 1) {
            for (lane, flux) in proposal.iter().enumerate() {
                h.0[i][t][lane] = h.0[i][t - 1][lane] + flux;
            }
        }
    }
    h
}
#[cfg(target_arch = "x86")]
use std::arch::x86::*;
#[cfg(target_arch = "x86_64")]
use std::arch::x86_64::*;

/// Every load/store covers exactly one contiguous [i32; 8], using unaligned
/// intrinsics. The caller checks AVX2 before entry. Registered histories lie in
/// [0,60], storage in [0,18], and differences in [-60,60]; no saturating or
/// approximate arithmetic. Computing K+(lagged-current) avoids a larger
/// intermediate. Full scalar invariant checks run after every produced history.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
#[target_feature(enable = "avx2")]
unsafe fn simulate_avx2(spec: Spec, a: [u8; LANES], b: [u8; LANES]) -> History {
    let mut h = History([[[0; LANES]; TIMES]; 4]);
    let c = _mm256_set1_epi32(CAP);
    let zero = _mm256_setzero_si256();
    for t in 1..TIMES {
        let mut src = [0i32; LANES];
        let mut sink = [0i32; LANES];
        for lane in 0..LANES {
            src[lane] = wave(a[lane], t);
            sink[lane] = wave(b[lane], t);
        }
        let mut z = [zero; 4];
        let lag = |i: usize, delay: usize| {
            if t <= delay {
                zero
            } else {
                _mm256_loadu_si256(h.0[i][t - delay].as_ptr().cast())
            }
        };
        let previous = |i: usize| _mm256_loadu_si256(h.0[i][t - 1].as_ptr().cast());
        let vacancy = _mm256_add_epi32(
            _mm256_set1_epi32(spec.storage(0)),
            _mm256_sub_epi32(lag(1, spec.b[0]), previous(0)),
        );
        z[0] = _mm256_min_epi32(
            c,
            _mm256_min_epi32(_mm256_loadu_si256(src.as_ptr().cast()), vacancy),
        );
        for i in 1..spec.k {
            let demand = _mm256_sub_epi32(lag(i - 1, spec.f[i - 1]), previous(i));
            let supply = _mm256_add_epi32(
                _mm256_set1_epi32(spec.storage(i)),
                _mm256_sub_epi32(lag(i + 1, spec.b[i]), previous(i)),
            );
            z[i] = _mm256_min_epi32(c, _mm256_min_epi32(demand, supply));
        }
        z[spec.k] = _mm256_min_epi32(
            c,
            _mm256_min_epi32(
                _mm256_loadu_si256(sink.as_ptr().cast()),
                _mm256_sub_epi32(lag(spec.k - 1, spec.f[spec.k - 1]), previous(spec.k)),
            ),
        );
        // Match the simultaneous scalar update, not in-place same-step relay.
        for (i, flux) in z.iter().enumerate().take(spec.k + 1) {
            let old = _mm256_loadu_si256(h.0[i][t - 1].as_ptr().cast());
            let value = _mm256_add_epi32(old, *flux);
            _mm256_storeu_si256(h.0[i][t].as_mut_ptr().cast(), value);
        }
    }
    h
}
fn avx2_available() -> bool {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    {
        false
    }
}
fn simulate(spec: Spec, a: [u8; LANES], b: [u8; LANES], simd: bool) -> History {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    if simd {
        // SAFETY: The only production caller obtains simd from runtime AVX2
        // detection; the parity test guards identically. Fixed arrays above
        // contain all eight initialized lanes for every load/store.
        return unsafe { simulate_avx2(spec, a, b) };
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let _ = simd;
    simulate_scalar(spec, a, b)
}
fn validate(h: &History, spec: Spec, a: [u8; LANES], b: [u8; LANES]) -> Result<(), String> {
    for lane in 0..LANES {
        for t in 0..TIMES {
            for i in 0..=spec.k {
                let v = h.0[i][t][lane];
                if !(0..=60).contains(&v) || (t == 0 && v != 0) {
                    return Err(format!(
                        "cumulative domain: segments={} lane={lane} boundary={i} t={t}",
                        spec.k
                    ));
                }
                if t > 0 && !(0..=CAP).contains(&(v - h.0[i][t - 1][lane])) {
                    return Err(format!("increment domain: lane={lane} boundary={i} t={t}"));
                }
            }
            for i in 0..spec.k {
                let occupied = h.0[i][t][lane] - h.0[i + 1][t][lane];
                let k = spec.storage(i);
                if !(0..=k).contains(&occupied)
                    || h.0[i + 1][t][lane] > at(h, i, t as isize - spec.f[i] as isize, lane)
                    || h.0[i][t][lane] > k + at(h, i + 1, t as isize - spec.b[i] as isize, lane)
                {
                    return Err(format!(
                        "storage/lag cone: segments={} lane={lane} link={i} t={t}",
                        spec.k
                    ));
                }
            }
            for i in 1..spec.k {
                let f = spec.f[..i].iter().sum::<usize>();
                let b = spec.b[i..spec.k].iter().sum::<usize>();
                let k = (i..spec.k).map(|j| spec.storage(j)).sum::<i32>();
                let expected = at(h, 0, t as isize - f as isize, lane)
                    .min(k + at(h, spec.k, t as isize - b as isize, lane));
                if h.0[i][t][lane] != expected {
                    return Err(format!(
                        "internal min-plus identity: segments={} lane={lane} boundary={i} t={t}",
                        spec.k
                    ));
                }
            }
            if t > 0
                && (h.0[0][t][lane] - h.0[0][t - 1][lane] > wave(a[lane], t)
                    || h.0[spec.k][t][lane] - h.0[spec.k][t - 1][lane] > wave(b[lane], t))
            {
                return Err(format!("external calendar budget: lane={lane} t={t}"));
            }
        }
    }
    Ok(())
}
#[derive(Default)]
struct Counts {
    pairs: u64,
    jam: u64,
    chains: u64,
}
fn batch(batch: usize, simd: bool) -> Result<Counts, String> {
    let (a, b) = calendars(batch);
    let base = simulate(SPECS[0], a, b, simd);
    validate(&base, SPECS[0], a, b)?;
    let mut counts = Counts {
        pairs: LANES as u64,
        jam: 0,
        chains: 1,
    };
    for lane in 0..LANES {
        if (0..TIMES).any(|t| base.0[0][t][lane] - base.0[1][t][lane] == 18) {
            counts.jam += 1;
        }
    }
    for spec in &SPECS[1..] {
        let h = simulate(*spec, a, b, simd);
        validate(&h, *spec, a, b)?;
        if h.0[0] != base.0[0] || h.0[spec.k] != base.0[1] {
            return Err(format!(
                "external subdivision discrepancy at calendar batch{batch},segments{}",
                spec.k
            ));
        }
        counts.chains += 1;
    }
    counts.chains *= LANES as u64;
    Ok(counts)
}
fn flux6(l: i64, r: i64) -> i64 {
    (6 * l).min(20).min(3 * (10 - r))
}
fn fv_scaled(i: i64, j: i64, k: i64, d: i64) -> (i64, i64) {
    (3 * d * j + 5 * (flux6(i, j) - flux6(j, k)), 30 * d)
}
fn finite_volume_checks() -> Result<u64, String> {
    let mut count = 0;
    for i in 0..=10 {
        for j in 0..=10 {
            for k in 0..=10 {
                for d in [10, 20, 40] {
                    let (n, den) = fv_scaled(i, j, k, d);
                    if n < 0 || n > den {
                        return Err(format!(
                            "exact finite-volume cone: i={i} j={j} k={k} denominator={d}"
                        ));
                    }
                    count += 1;
                }
            }
        }
    }
    Ok(count)
}
fn ceil_positive(n: i64, d: i64) -> i64 {
    n / d + i64::from(n % d != 0)
}
fn shock_speed() -> String {
    // ((1)-(2))/((4/5)-(1/5)), evaluated with exact integer scaling.
    let numerator = (1i64 - 2) * 5;
    let denominator = 4i64 - 1;
    let (mut a, mut b) = (numerator.abs(), denominator);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    format!("{}/{}", numerator / a, denominator / a)
}
/// Execute the complete frozen finite audit. Output has exactly the seven
/// historical fields; worker/SIMD choices cannot change its semantic payload.
pub fn audit(threads: usize, mode: &str) -> Result<Value, String> {
    if ![1, 2, 4].contains(&threads) {
        return Err("K04 audit workers must be 1, 2, or 4".into());
    }
    let simd = match mode {
        "scalar" => false,
        "auto" => avx2_available(),
        _ => return Err("K04 audit mode must be scalar or auto".into()),
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let counts = pool.install(|| {
        (0..BATCHES)
            .into_par_iter()
            .map(|i| batch(i, simd))
            .try_reduce(Counts::default, |a, b| {
                Ok(Counts {
                    pairs: a.pairs + b.pairs,
                    jam: a.jam + b.jam,
                    chains: a.chains + b.chains,
                })
            })
    })?;
    let finite_volume_cone_cases = finite_volume_checks()?;
    let unsplit = ceil_positive(3, 1);
    let split = 2 * ceil_positive(3, 2);
    if unsplit != 3 || split != 4 {
        return Err("nonaligned per-cell ceiling witness failed".into());
    }
    Ok(json!({
        "status":"VERIFIED_SCOPED",
        "calendar_pairs":counts.pairs,
        "full_storage_pairs":counts.jam,
        "chain_cases":counts.chains,
        "finite_volume_cone_cases":finite_volume_cone_cases,
        "ceil_counterexample":[unsplit,split],
        "shock_speed":shock_speed()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn selected_calendars() -> ([u8; LANES], [u8; LANES]) {
        (
            [0, 63, 63, 21, 42, 1, 32, 17],
            [63, 0, 63, 42, 21, 32, 1, 17],
        )
    }
    #[test]
    fn source_sink_storage_and_first_passage() {
        let (a, b) = selected_calendars();
        let h = simulate_scalar(SPECS[0], a, b);
        validate(&h, SPECS[0], a, b).unwrap();
        for t in 0..TIMES {
            assert_eq!(h.0[0][t][0], 0, "no source creates no admitted mass");
            assert_eq!(h.0[1][t][0], 0, "no source creates no completed mass");
            assert_eq!(h.0[1][t][1], 0, "closed sink cannot complete mass");
            assert_eq!(h.0[0][t][1], (2 * t as i32).min(18));
        }
        assert_eq!(h.0[1][3][2], 0);
        assert_eq!(
            h.0[1][4][2], 2,
            "entry at t=1 plus forward lag3 exits at t=4"
        );
        assert_eq!(h.0[1][30][2], 54);
        assert_eq!(h.0[0][30][2], 60);
    }
    #[test]
    fn subdivisions_preserve_complete_boundary_histories() {
        let (a, b) = selected_calendars();
        let base = simulate_scalar(SPECS[0], a, b);
        for spec in &SPECS[1..] {
            let h = simulate_scalar(*spec, a, b);
            validate(&h, *spec, a, b).unwrap();
            assert_eq!(h.0[0], base.0[0]);
            assert_eq!(h.0[spec.k], base.0[1]);
        }
    }
    #[test]
    fn all_scalar_simd_histories_are_identical() {
        if !avx2_available() {
            return;
        }
        for batch in 0..BATCHES {
            let (a, b) = calendars(batch);
            for spec in SPECS {
                let scalar = simulate_scalar(spec, a, b);
                let vector = simulate(spec, a, b, true);
                assert_eq!(scalar, vector, "batch={batch},segments={}", spec.k);
            }
        }
    }
    #[test]
    fn frozen_finite_oracle_fields() {
        assert_eq!(
            audit(1, "scalar").unwrap(),
            serde_json::json!({
                "status":"VERIFIED_SCOPED",
                "calendar_pairs":4096,"full_storage_pairs":57,
                "chain_cases":12288,"finite_volume_cone_cases":3993,
                "ceil_counterexample":[3,4],"shock_speed":"-5/3"
            })
        );
    }
    #[test]
    fn worker_and_runtime_dispatch_outputs_are_identical() {
        let scalar = audit(1, "scalar").unwrap();
        for workers in [1, 2, 4] {
            assert_eq!(scalar, audit(workers, "auto").unwrap());
        }
    }
    #[test]
    fn exact_fv_extremes_and_ceil_witness() {
        assert_eq!(flux6(0, 10), 0);
        assert_eq!(flux6(10, 0), 20);
        assert_eq!(fv_scaled(10, 0, 0, 10), (100, 300));
        assert_eq!(fv_scaled(0, 10, 0, 10), (200, 300));
        assert_eq!(finite_volume_checks().unwrap(), 3993);
        assert_eq!(ceil_positive(3, 1), 3);
        assert_eq!(2 * ceil_positive(3, 2), 4);
        assert_eq!(shock_speed(), "-5/3");
    }
    #[test]
    fn rejects_unregistered_resources_and_modes() {
        for n in [0, 3, 5, usize::MAX] {
            assert!(audit(n, "scalar").is_err());
        }
        assert!(audit(1, "avx2-forced").is_err());
    }
}
