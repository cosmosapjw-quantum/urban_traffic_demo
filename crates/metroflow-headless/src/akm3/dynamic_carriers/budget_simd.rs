//! K10 lane-local SIMD arithmetic. Ordered node allocation remains scalar.
use super::*;
pub(super) fn available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}
/// This is a vectorized checked min/subtract, NOT parallel shared allocation.
/// Operands [delayed_A,B,K+delayed_B,A,C], all unsigned u64.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn four(v: [[u64; 5]; 4]) -> Result<[(u64, u64); 4]> {
    use std::arch::x86_64::*;
    let gather = |k: usize| [v[0][k], v[1][k], v[2][k], v[3][k]];
    let a = gather(0);
    let b = gather(1);
    let k = gather(2);
    let n = gather(3);
    let c = gather(4);
    // Stack arrays contain four initialized u64s, unaligned loads/stores are legal.
    let a = unsafe { _mm256_loadu_si256(a.as_ptr().cast()) };
    let b = unsafe { _mm256_loadu_si256(b.as_ptr().cast()) };
    let k = unsafe { _mm256_loadu_si256(k.as_ptr().cast()) };
    let n = unsafe { _mm256_loadu_si256(n.as_ptr().cast()) };
    let c = unsafe { _mm256_loadu_si256(c.as_ptr().cast()) };
    let sign = _mm256_set1_epi64x(i64::MIN);
    let gt = |x, y| _mm256_cmpgt_epi64(_mm256_xor_si256(x, sign), _mm256_xor_si256(y, sign));
    let invalid = _mm256_or_si256(gt(b, a), gt(n, k));
    if _mm256_movemask_epi8(invalid) != 0 {
        return Err("negative SIMD old-state budget".into());
    }
    let d = _mm256_sub_epi64(a, b);
    let s = _mm256_sub_epi64(k, n);
    let min = |x| _mm256_blendv_epi8(x, c, gt(x, c));
    let mut sd = [0u64; 4];
    let mut sr = [0u64; 4];
    unsafe {
        _mm256_storeu_si256(sd.as_mut_ptr().cast(), min(d));
        _mm256_storeu_si256(sr.as_mut_ptr().cast(), min(s));
    }
    Ok(std::array::from_fn(|i| (sd[i], sr[i])))
}
pub(super) fn fill(ds: &[Delay], out: &mut [(u64, u64)], simd: bool) -> Result<()> {
    if ds.len() != out.len() {
        return Err("budget shape".into());
    }
    let mut j = 0;
    #[cfg(target_arch = "x86_64")]
    if simd {
        // The caller enables this only after runtime feature detection; also check
        // here to keep the safety boundary local and support direct tests.
        if !available() {
            return Err("AVX2 unavailable".into());
        }
        while j + 4 <= ds.len() {
            let v = [
                ds[j].budget_operands()?,
                ds[j + 1].budget_operands()?,
                ds[j + 2].budget_operands()?,
                ds[j + 3].budget_operands()?,
            ];
            let r = unsafe { four(v) }?;
            out[j..j + 4].copy_from_slice(&r);
            j += 4;
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    let _ = simd;
    for i in j..ds.len() {
        out[i] = ds[i].budgets()?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_history_scalar_and_auto_equal() {
        let mut ds = (0..9)
            .map(|i| Delay::new(10 + 10 * i, 1, 4, 1000, HistoryMode::Ring).unwrap())
            .collect::<Vec<_>>();
        let mut a = vec![(0, 0); ds.len()];
        let mut b = a.clone();
        for t in 0..600 {
            fill(&ds, &mut a, false).unwrap();
            fill(&ds, &mut b, available()).unwrap();
            assert_eq!(a, b);
            for (i, d) in ds.iter_mut().enumerate() {
                let (s, r) = a[i];
                let add = if (t + i) % 7 < 3 {
                    r.min((37 * (i + 1)) as u64)
                } else {
                    0
                };
                let sub = if (t + i) % 11 < 9 {
                    s.min((91 * (i + 1)) as u64)
                } else {
                    0
                };
                d.commit(add, sub).unwrap();
            }
        }
    }
    #[cfg(target_arch = "x86_64")]
    #[test]
    fn unsigned_extreme_and_negative_lane() {
        if !available() {
            return;
        }
        let m = u64::MAX;
        let h = 1u64 << 63;
        let v = [
            [m, 0, m, m - 3, m],
            [h, h - 1, m, h, h],
            [0, 0, h, 0, m],
            [m, h, h, h, 3],
        ];
        let got = unsafe { four(v) }.unwrap();
        let expect = v.map(|[a, b, k, n, c]| ((a - b).min(c), (k - n).min(c)));
        assert_eq!(got, expect);
        let mut bad = v;
        bad[2][1] = 1;
        assert!(unsafe { four(bad) }.is_err());
    }
}
