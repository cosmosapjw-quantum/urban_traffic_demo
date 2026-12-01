//! Independent native K06 finite oracle: no production timetable imports.
//! Preserves all 131072 chain comparisons and 6144 top-k comparisons.
//! Capacity-independent brute enumeration is reused, not replaced by the
//! formula under test. Clock inputs use ticks for timestamps, seconds for lags.
use rayon::prelude::*;
use serde_json::{json, Value};

const LANES: usize = 8;
const BLOCKS: usize = 512;
const CAPACITY_CASES: usize = 256;

fn digits<const N: usize>(mut code: usize, base: usize) -> [i32; N] {
    let mut out = [0; N];
    for value in out.iter_mut().rev() {
        *value = (code % base) as i32;
        code /= base;
    }
    debug_assert_eq!(code, 0);
    out
}

fn valid_mass(block: usize) -> [i32; 3] {
    let mass = digits::<3>(block / 8, 4);
    let mask = digits::<3>(block % 8, 2);
    std::array::from_fn(|i| mass[i] * mask[i])
}

fn capacities(start: usize) -> [[i32; LANES]; 4] {
    let mut out = [[0; LANES]; 4];
    for lane in 0..LANES {
        let c = digits::<4>(start + lane, 4);
        for i in 0..4 {
            out[i][lane] = c[i];
        }
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
struct Batch {
    cap: [i32; LANES],
    upper: [i32; LANES],
    prefix: [[i32; LANES]; 3],
}

fn scalar_batch(v: [i32; 3], caps: &[[i32; LANES]; 4]) -> Batch {
    let mut out = Batch {
        cap: [0; LANES],
        upper: [0; LANES],
        prefix: [[0; LANES]; 3],
    };
    for lane in 0..LANES {
        let c = caps.iter().map(|x| x[lane]).min().unwrap();
        out.cap[lane] = c;
        out.upper[lane] = v.iter().sum::<i32>().min(c);
        let mut remaining = c;
        let mut sum = 0;
        for (i, value) in v.iter().enumerate() {
            let chosen = (*value).min(remaining);
            remaining -= chosen;
            sum += chosen;
            out.prefix[i][lane] = sum;
        }
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2_batch(v: [i32; 3], caps: &[[i32; LANES]; 4]) -> Batch {
    use std::arch::x86_64::*;
    let mut out = Batch {
        cap: [0; LANES],
        upper: [0; LANES],
        prefix: [[0; LANES]; 3],
    };
    // SAFETY: caller checks AVX2. Every input/output array has eight initialized
    // i32 lanes. All values lie in 0..=9; add/sub/min are exact and do not overflow.
    let mut cap = _mm256_loadu_si256(caps[0].as_ptr().cast());
    for row in caps.iter().skip(1) {
        cap = _mm256_min_epi32(cap, _mm256_loadu_si256(row.as_ptr().cast()));
    }
    _mm256_storeu_si256(out.cap.as_mut_ptr().cast(), cap);
    _mm256_storeu_si256(
        out.upper.as_mut_ptr().cast(),
        _mm256_min_epi32(cap, _mm256_set1_epi32(v.iter().sum())),
    );
    let mut remaining = cap;
    let mut sum = _mm256_setzero_si256();
    for (i, value) in v.iter().enumerate() {
        let chosen = _mm256_min_epi32(_mm256_set1_epi32(*value), remaining);
        remaining = _mm256_sub_epi32(remaining, chosen);
        sum = _mm256_add_epi32(sum, chosen);
        _mm256_storeu_si256(out.prefix[i].as_mut_ptr().cast(), sum);
    }
    out
}

fn avx2_available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

fn batch(v: [i32; 3], caps: &[[i32; LANES]; 4], simd: bool) -> Batch {
    #[cfg(target_arch = "x86_64")]
    if simd {
        // SAFETY: run() sets simd only after feature detection; tests do likewise.
        return unsafe { avx2_batch(v, caps) };
    }
    let _ = simd;
    scalar_batch(v, caps)
}

#[derive(Default)]
struct Chain {
    cases: u64,
    candidates: u64,
    brute_feasible_capacity_pairs: u64,
    brute_prefix_updates: u64,
    logical_feasible_allocations: u64,
    prefix_comparisons: u64,
    cap_counts: [u64; 4],
}

impl Chain {
    fn combine(mut self, rhs: Self) -> Self {
        // Finite domains bound every total below 2^32; this is an exact,
        // order-independent integer reduction.
        self.cases += rhs.cases;
        self.candidates += rhs.candidates;
        self.brute_feasible_capacity_pairs += rhs.brute_feasible_capacity_pairs;
        self.brute_prefix_updates += rhs.brute_prefix_updates;
        self.logical_feasible_allocations += rhs.logical_feasible_allocations;
        self.prefix_comparisons += rhs.prefix_comparisons;
        for i in 0..4 {
            self.cap_counts[i] += rhs.cap_counts[i];
        }
        self
    }
}

fn chain_block(block: usize, simd: bool) -> Result<Chain, String> {
    let v = valid_mass(block);
    let mut out = Chain::default();
    let mut best = [0i32; 4];
    let mut best_prefix = [[0i32; 3]; 4];
    let mut feasible = [0u64; 4];
    // Independent exact enumeration. No greedy/closed-form result enters here.
    for x0 in 0..=v[0] {
        for x1 in 0..=v[1] {
            for x2 in 0..=v[2] {
                out.candidates += 1;
                let prefixes = [x0, x0 + x1, x0 + x1 + x2];
                for c in 0..4usize {
                    if prefixes[2] <= c as i32 {
                        feasible[c] += 1;
                        out.brute_feasible_capacity_pairs += 1;
                        best[c] = best[c].max(prefixes[2]);
                        for (i, prefix) in prefixes.iter().enumerate() {
                            best_prefix[c][i] = best_prefix[c][i].max(*prefix);
                            out.brute_prefix_updates += 1;
                        }
                    }
                }
            }
        }
    }
    // Every original capacity tuple is retained, including all duplicates of C.
    for start in (0..CAPACITY_CASES).step_by(LANES) {
        let caps = capacities(start);
        let answer = batch(v, &caps, simd);
        for lane in 0..LANES {
            let c = caps.iter().map(|row| row[lane]).min().unwrap() as usize;
            if answer.cap[lane] != c as i32
                || answer.upper[lane] != best[c]
                || answer.prefix[2][lane] != best[c]
            {
                return Err(format!("K06 cut block {block} capacity {}", start + lane));
            }
            for i in 0..3 {
                if answer.prefix[i][lane] != best_prefix[c][i] {
                    return Err(format!(
                        "K06 prefix block {block} capacity {} index {i}",
                        start + lane
                    ));
                }
                out.prefix_comparisons += 1;
            }
            out.logical_feasible_allocations += feasible[c];
            out.cap_counts[c] += 1;
            out.cases += 1;
        }
    }
    Ok(out)
}

struct TopK {
    cases: u64,
    subsets: u64,
    subsets_by_k: [u64; 6],
}

fn top_k() -> Result<TopK, String> {
    let mut out = TopK {
        cases: 0,
        subsets: 0,
        subsets_by_k: [0; 6],
    };
    for code in 0..1024 {
        let weights = digits::<5>(code, 4);
        let mut best = [0i32; 6];
        for mask in 0..32u32 {
            let k = mask.count_ones() as usize;
            let sum: i32 = (0..5)
                .filter(|i| mask & (1 << i) != 0)
                .map(|i| weights[i])
                .sum();
            best[k] = best[k].max(sum);
            out.subsets += 1;
            out.subsets_by_k[k] += 1;
        }
        let mut sorted = weights;
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        let mut prefix = 0;
        for k in 0..=5 {
            if k > 0 {
                prefix += sorted[k - 1];
            }
            if prefix != best[k] {
                return Err(format!("K06 top-k vector {code} k {k}"));
            }
            out.cases += 1;
        }
    }
    Ok(out)
}

fn readiness(home_tick: u64, out_end: u64, dwell_s: u64, access_s: u64) -> Result<u64, String> {
    let dwell_tick = dwell_s
        .checked_mul(32)
        .ok_or("K06 dwell clock overflow")?
        .max(1);
    let access_tick = access_s
        .checked_mul(32)
        .ok_or("K06 access clock overflow")?;
    let after_parent = out_end
        .checked_add(dwell_tick)
        .ok_or("K06 parent clock overflow")?;
    home_tick
        .max(after_parent)
        .checked_add(access_tick)
        .ok_or_else(|| "K06 return clock overflow".into())
}

#[derive(Default)]
struct Lag {
    states: u64,
    departures: u64,
    eligible: u64,
    ineligible: u64,
    sharp: u64,
    max_ready: u64,
    max_depart: u64,
    overflow_rejections: u64,
    boundary_acceptances: u64,
}

fn strict_lag() -> Result<Lag, String> {
    let mut out = Lag::default();
    for home in 0..64u64 {
        for parent in 0..64u64 {
            for dwell in 0..4u64 {
                for access in 0..4u64 {
                    let ready = readiness(home, parent, dwell, access)?;
                    if ready < parent + 1 {
                        return Err("K06 strict lag".into());
                    }
                    if ready == parent + 1 {
                        if dwell != 0 || access != 0 || home > parent + 1 {
                            return Err("K06 sharp lag boundary".into());
                        }
                        out.sharp += 1;
                    }
                    out.max_ready = out.max_ready.max(ready);
                    for depart in [
                        ready.checked_sub(1).ok_or("K06 departure underflow")?,
                        ready,
                        ready.checked_add(1).ok_or("K06 departure overflow")?,
                    ] {
                        if depart >= ready {
                            if depart <= parent {
                                return Err("K06 eligible departure not strictly later".into());
                            }
                            out.eligible += 1;
                        } else {
                            out.ineligible += 1;
                        }
                        out.max_depart = out.max_depart.max(depart);
                        out.departures += 1;
                    }
                    out.states += 1;
                }
            }
        }
    }
    let too_many_seconds = u64::MAX / 32 + 1;
    for (h, t, d, a) in [
        (0, u64::MAX, 0, 0),
        (0, 0, too_many_seconds, 0),
        (0, 0, 0, too_many_seconds),
        (u64::MAX, 0, 0, 1),
    ] {
        if readiness(h, t, d, a).is_ok() {
            return Err("K06 clock overflow accepted".into());
        }
        out.overflow_rejections += 1;
    }
    for (h, t) in [(u64::MAX, 0), (0, u64::MAX - 1)] {
        if readiness(h, t, 0, 0)? != u64::MAX {
            return Err("K06 valid maximum clock rejected".into());
        }
        out.boundary_acceptances += 1;
    }
    Ok(out)
}

struct Report {
    chain: Chain,
    top: TopK,
    lag: Lag,
}

impl Report {
    fn compatibility(&self) -> Value {
        json!({
            "chain_exhaustive_cases": self.chain.cases,
            "top_k_exhaustive_cases": self.top.cases,
            "tight_clear_true_red_false": true,
            "strict_lag": true
        })
    }

    fn coverage(&self) -> Value {
        json!({
            "schema": "metroflow_k06_native_audit_coverage_v1",
            "status": "FINITE_ASSERTIONS_VERIFIED",
            "compatibility": self.compatibility(),
            "allocation_candidates": self.chain.candidates,
            "brute_feasible_allocation_capacity_pairs": self.chain.brute_feasible_capacity_pairs,
            "brute_prefix_updates": self.chain.brute_prefix_updates,
            "logical_feasible_allocations_represented": self.chain.logical_feasible_allocations,
            "prefix_maximum_checks": self.chain.prefix_comparisons,
            "capacity_minimum_counts": self.chain.cap_counts,
            "top_k_subset_candidates": self.top.subsets,
            "top_k_subsets_by_k": self.top.subsets_by_k,
            "strict_lag": {
                "states": self.lag.states,
                "departures_checked": self.lag.departures,
                "eligible_departures": self.lag.eligible,
                "ineligible_departures": self.lag.ineligible,
                "sharp_boundary_states": self.lag.sharp,
                "ticks_per_second": 32,
                "home_out_end_tick_domain": [0, 63],
                "dwell_access_second_domain": [0, 3],
                "max_ready_tick": self.lag.max_ready,
                "max_depart_tick": self.lag.max_depart,
                "overflow_rejection_checks": self.lag.overflow_rejections,
                "boundary_acceptance_checks": self.lag.boundary_acceptances
            }
        })
    }
}

fn run(threads: usize, mode: &str) -> Result<Report, String> {
    if ![1, 2, 4].contains(&threads) {
        return Err("K06 workers must be 1, 2, or 4".into());
    }
    let simd = match mode {
        "scalar" => false,
        "auto" => avx2_available(),
        _ => return Err("K06 mode must be scalar or auto".into()),
    };
    let chain = if threads == 1 {
        (0..BLOCKS).try_fold(Chain::default(), |sum, block| {
            Ok::<_, String>(sum.combine(chain_block(block, simd)?))
        })?
    } else {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| e.to_string())?;
        pool.install(|| {
            (0..BLOCKS)
                .into_par_iter()
                .map(|block| chain_block(block, simd))
                .try_reduce(Chain::default, |a, b| Ok(a.combine(b)))
        })?
    };
    let top = top_k()?;
    let lag = strict_lag()?;
    if chain.cases != 131_072
        || chain.candidates != 2_744
        || chain.logical_feasible_allocations != 187_835
        || chain.prefix_comparisons != 393_216
        || chain.cap_counts != [89_600, 33_280, 7_680, 512]
        || top.cases != 6_144
        || top.subsets != 32_768
        || top.subsets_by_k != [1_024, 5_120, 10_240, 10_240, 5_120, 1_024]
        || lag.states != 65_536
        || lag.departures != 196_608
        || lag.eligible != 131_072
        || lag.ineligible != 65_536
        || lag.sharp != 2_143
        || lag.max_ready != 255
        || lag.max_depart != 256
        || lag.overflow_rejections != 4
        || lag.boundary_acceptances != 2
    {
        return Err("K06 finite domain coverage mismatch".into());
    }
    let clear = 270u64;
    let red = 846u64;
    let change = 5 * 32;
    if !(clear + change <= 20 * 32 && 20 * 32 < red + change && red + change < 60 * 32) {
        return Err("K06 clear/red timing witness".into());
    }
    Ok(Report { chain, top, lag })
}

/// The four frozen fields, semantically identical to the archival Python JSON.
pub fn audit(threads: usize, mode: &str) -> Result<Value, String> {
    Ok(run(threads, mode)?.compatibility())
}

/// Actual finite coverage, including newly asserted strict lag and overflow.
pub fn coverage(threads: usize, mode: &str) -> Result<Value, String> {
    Ok(run(threads, mode)?.coverage())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Detect lost cases, false success, changed compatibility, or a bad
    // optimization/reduction. Expected values come from the independent R07.
    #[test]
    fn frozen_oracle_and_worker_mode_parity() {
        let expected = json!({
            "chain_exhaustive_cases": 131072,
            "top_k_exhaustive_cases": 6144,
            "tight_clear_true_red_false": true,
            "strict_lag": true
        });
        let baseline = coverage(1, "scalar").unwrap();
        assert_eq!(baseline["compatibility"], expected);
        assert_eq!(baseline["allocation_candidates"], 2744);
        assert_eq!(baseline["logical_feasible_allocations_represented"], 187835);
        assert_eq!(baseline["prefix_maximum_checks"], 393216);
        assert_eq!(baseline["top_k_subset_candidates"], 32768);
        assert_eq!(baseline["strict_lag"]["states"], 65536);
        assert_eq!(baseline["strict_lag"]["departures_checked"], 196608);
        assert_eq!(baseline["strict_lag"]["sharp_boundary_states"], 2143);
        for workers in [1, 2, 4] {
            for mode in ["scalar", "auto"] {
                assert_eq!(coverage(workers, mode).unwrap(), baseline);
                assert_eq!(audit(workers, mode).unwrap(), expected);
            }
        }
    }

    // Detect any lane permutation, wrong min, in-place prefix mix, or bad SIMD
    // operand over every 512 x 256 registered independent capacity case.
    #[test]
    fn vector_lanes_match_scalar_full_domain() {
        if avx2_available() {
            for block in 0..BLOCKS {
                let v = valid_mass(block);
                for start in (0..CAPACITY_CASES).step_by(LANES) {
                    let caps = capacities(start);
                    assert_eq!(batch(v, &caps, true), scalar_batch(v, &caps));
                }
            }
        }
    }

    // Detect wraparound and an overstrict guard that rejects valid u64::MAX.
    #[test]
    fn clock_boundaries_and_invalid_arguments() {
        assert_eq!(readiness(0, 0, 0, 0).unwrap(), 1);
        assert_eq!(readiness(63, 63, 3, 3).unwrap(), 255);
        assert_eq!(readiness(u64::MAX, 0, 0, 0).unwrap(), u64::MAX);
        assert_eq!(readiness(0, u64::MAX - 1, 0, 0).unwrap(), u64::MAX);
        assert!(readiness(0, u64::MAX, 0, 0).is_err());
        assert!(readiness(0, 0, u64::MAX / 32 + 1, 0).is_err());
        assert!(readiness(0, 0, 0, u64::MAX / 32 + 1).is_err());
        assert!(readiness(u64::MAX, 0, 0, 1).is_err());
        for workers in [0, 3, 5, usize::MAX] {
            assert!(audit(workers, "auto").is_err());
        }
        assert!(audit(1, "forced").is_err());
        assert!(coverage(1, "").is_err());
    }
}
