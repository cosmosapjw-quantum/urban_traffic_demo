//! Independent native port of frozen K05 finite rank/readiness oracle.
use rayon::prelude::*;
use serde_json::{json, Value};
fn split(n: usize) -> Result<u64, String> {
    let mut count = 0;
    for a in 0..n {
        for b in a + 1..=n {
            let mut seq = [0u8; 16];
            for (i, v) in seq[..b - a].iter_mut().enumerate() {
                *v = (a + i) as u8;
            }
            for k in 0..=b - a {
                let mut joined = [0u8; 16];
                joined[..k].copy_from_slice(&seq[..k]);
                joined[k..b - a].copy_from_slice(&seq[k..b - a]);
                if joined[..b - a] != seq[..b - a] {
                    return Err("ordered split".into());
                }
                for w in [5, 8, 10] {
                    if k * w + (b - a - k) * w != (b - a) * w {
                        return Err("split mark".into());
                    }
                    count += 1;
                }
            }
        }
    }
    Ok(count)
}
fn ready_scalar(p: i32, s: i32) -> [i32; 8] {
    std::array::from_fn(|d| s.max(p + d as i32).max(p + 1))
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn ready_vector(p: i32, s: i32) -> [i32; 8] {
    use std::arch::x86_64::*;
    let mut out = [0i32; 8];
    let d = _mm256_setr_epi32(0, 1, 2, 3, 4, 5, 6, 7);
    let t = _mm256_max_epi32(
        _mm256_max_epi32(
            _mm256_set1_epi32(s),
            _mm256_add_epi32(_mm256_set1_epi32(p), d),
        ),
        _mm256_set1_epi32(p + 1),
    );
    // SAFETY: eight initialized i32 output lanes; caller checks AVX2.
    _mm256_storeu_si256(out.as_mut_ptr().cast(), t);
    out
}
fn available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::arch::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}
fn ready(p: i32, s: i32, simd: bool) -> [i32; 8] {
    #[cfg(target_arch = "x86_64")]
    if simd {
        return unsafe { ready_vector(p, s) };
    }
    let _ = simd;
    ready_scalar(p, s)
}
pub fn audit(threads: usize, mode: &str) -> Result<Value, String> {
    if ![1, 2, 4].contains(&threads) {
        return Err("K05 workers 1/2/4".into());
    }
    let simd = match mode {
        "scalar" => false,
        "auto" => available(),
        _ => return Err("K05 mode scalar|auto".into()),
    };
    let checks = if threads == 1 {
        (1..=16).try_fold(0, |sum, n| Ok::<u64, String>(sum + split(n)?))?
    } else {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|e| e.to_string())?;
        pool.install(|| {
            (1..=16usize)
                .into_par_iter()
                .map(split)
                .try_reduce(|| 0, |a, b| Ok(a + b))
        })?
    };
    let mut n = 0;
    for p in 0..8 {
        for s in 0..8 {
            for (d, t) in ready(p, s, simd).into_iter().enumerate() {
                if !(t > p && t >= p + d as i32 && t >= s) {
                    return Err("causal readiness".into());
                }
                n += 1;
            }
        }
    }
    let a = [0u8, 1];
    let b = [1u8, 0];
    let mut sorted = b;
    sorted.sort_unstable();
    let witness = a[..1] != b[..1] && a == sorted;
    if !witness {
        return Err("order witness".into());
    }
    Ok(json!({"split_weight_checks":checks,"readiness_checks":n,"moment_counterexample":witness}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn k05_exact_complete_oracle() {
        let base = audit(1, "scalar").unwrap();
        assert_eq!(
            base,
            json!({"split_weight_checks":14076,"readiness_checks":512,"moment_counterexample":true})
        );
        for n in [1, 2, 4] {
            assert_eq!(base, audit(n, "auto").unwrap());
        }
    }
    #[test]
    fn k05_all_readiness_lanes() {
        if available() {
            for p in 0..8 {
                for s in 0..8 {
                    assert_eq!(ready(p, s, true), ready_scalar(p, s));
                }
            }
        }
        assert!(audit(3, "auto").is_err());
        assert!(audit(1, "forced").is_err());
    }
}
