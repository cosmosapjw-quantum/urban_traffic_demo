use serde::Deserialize;
#[repr(C)]
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct Counts {
    pub a: u64,
    pub b: u64,
}
fn occ(x: Counts, k: u64) -> bool {
    x.a.checked_sub(x.b).is_some_and(|v| v <= k)
}
fn rate(p: Counts, x: Counts, c: u64) -> bool {
    x.a.checked_sub(p.a).is_some_and(|v| v <= c) && x.b.checked_sub(p.b).is_some_and(|v| v <= c)
}
fn scalar(s: &[Counts], k: u64, c: u64) -> bool {
    s.iter().all(|&x| occ(x, k)) && s.windows(2).all(|x| rate(x[0], x[1], c))
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx2(s: &[Counts], k: u64, c: u64) -> bool {
    use std::arch::x86_64::*;
    if s.is_empty() {
        return true;
    }
    if !occ(s[0], k) {
        return false;
    }
    let zero = _mm256_setzero_si256();
    let cap = _mm256_set1_epi64x(k as i64);
    let step = _mm256_set1_epi64x(c as i64);
    let mut i = 1;
    while i + 1 < s.len() {
        let x = _mm256_loadu_si256(s.as_ptr().add(i).cast());
        let p = _mm256_loadu_si256(s.as_ptr().add(i - 1).cast());
        let d = _mm256_sub_epi64(x, p);
        let a = _mm256_permute4x64_epi64::<0xa0>(x);
        let b = _mm256_permute4x64_epi64::<0xf5>(x);
        let o = _mm256_sub_epi64(a, b);
        let bad = _mm256_or_si256(
            _mm256_or_si256(_mm256_cmpgt_epi64(zero, d), _mm256_cmpgt_epi64(d, step)),
            _mm256_or_si256(_mm256_cmpgt_epi64(zero, o), _mm256_cmpgt_epi64(o, cap)),
        );
        if _mm256_movemask_epi8(bad) != 0 {
            return false;
        }
        i += 2;
    }
    if i < s.len() {
        occ(s[i], k) && rate(s[i - 1], s[i], c)
    } else {
        true
    }
}
fn segment(s: &[Counts], k: u64, c: u64, simd: bool) -> bool {
    #[cfg(target_arch = "x86_64")]
    if simd
        && std::arch::is_x86_feature_detected!("avx2")
        && k <= i64::MAX as u64
        && c <= i64::MAX as u64
        && s.iter()
            .all(|v| v.a <= i64::MAX as u64 && v.b <= i64::MAX as u64)
    {
        // The signed-range guard prevents wrapped subtractions; each load covers two complete rows.
        return unsafe { avx2(s, k, c) };
    }
    scalar(s, k, c)
}
pub(super) fn valid(hist: &[Counts], n: u64, k: u64, c: u64, simd: bool) -> bool {
    if hist.is_empty() {
        return false;
    }
    let len = hist.len() as u64;
    let count = n.saturating_add(1).min(len) as usize;
    let start = ((n.saturating_sub(count as u64 - 1)) % len) as usize;
    let first = count.min(hist.len() - start);
    let x = &hist[start..start + first];
    let y = &hist[..count - first];
    segment(x, k, c, simd)
        && segment(y, k, c, simd)
        && (y.is_empty() || rate(x[x.len() - 1], y[0], c))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ring_wrap_and_bad_rate() {
        let mut x = [
            Counts { a: 4, b: 3 },
            Counts { a: 5, b: 4 },
            Counts { a: 3, b: 2 },
        ];
        assert!(valid(&x, 4, 2, 1, false));
        assert!(valid(&x, 4, 2, 1, true));
        x[0].a = 7;
        assert!(!valid(&x, 4, 2, 1, false));
        assert!(!valid(&x, 4, 2, 1, true));
    }
    #[test]
    fn exhaustive_scalar_simd() {
        for mask in 0..4096u64 {
            let mut z = mask;
            let mut x = [Counts { a: 0, b: 0 }; 3];
            for y in &mut x {
                y.a = z & 3;
                z >>= 2;
                y.b = z & 3;
                z >>= 2;
            }
            for n in 0..6 {
                assert_eq!(valid(&x, n, 2, 1, false), valid(&x, n, 2, 1, true));
            }
        }
    }
    #[test]
    fn signed_range_fallback() {
        let x = [
            Counts {
                a: u64::MAX - 1,
                b: u64::MAX - 2,
            },
            Counts {
                a: u64::MAX,
                b: u64::MAX - 1,
            },
        ];
        assert!(valid(&x, 1, 1, 1, true));
    }
}
