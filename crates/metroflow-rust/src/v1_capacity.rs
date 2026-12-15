//! Window order is part of the numeric contract. Each SIMD lane uses one multiplication.
pub(super) fn factors(out: &mut [f64], windows: &[(usize, f64, f64, f64)], mid: f64) {
    out.fill(1.);
    for &(i, a, b, x) in windows {
        if a <= mid && mid < b {
            if let Some(slot) = out.get_mut(i) {
                *slot *= x;
            }
        }
    }
}

#[inline]
pub(super) fn budgets(src: &[f64], dst: &mut [f64], dt: f64) {
    assert_eq!(src.len(), dst.len());
    #[cfg(target_arch = "x86_64")]
    if src.len() >= 4 && std::arch::is_x86_feature_detected!("avx") {
        // SAFETY: dispatch checks CPU/OS support; the slices are disjoint and equally long.
        return unsafe { avx(src, dst, dt) };
    }
    scalar(src, dst, dt);
}
fn scalar(src: &[f64], dst: &mut [f64], dt: f64) {
    for (r, b) in src.iter().zip(dst) {
        *b = *r * dt;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx")]
unsafe fn avx(src: &[f64], dst: &mut [f64], dt: f64) {
    use std::arch::x86_64::*;
    let width = src.len() / 4 * 4;
    let step = _mm256_set1_pd(dt);
    for i in (0..width).step_by(4) {
        // SAFETY: i+4 <= width <= both lengths. Unaligned accesses are supported.
        unsafe {
            let v = _mm256_loadu_pd(src.as_ptr().add(i));
            _mm256_storeu_pd(dst.as_mut_ptr().add(i), _mm256_mul_pd(v, step));
        }
    }
    scalar(&src[width..], &mut dst[width..], dt);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn q08_capacity_boundary_product_and_tail_bits() {
        let w = [
            (1, 0., 2., 0.1),
            (1, 1., 3., 0.3),
            (0, 1., 2., 0.),
            (1, 0., 5., 0.7),
        ];
        for t in [0., 1., 2., 3., 5.] {
            let mut f = [88.; 3];
            factors(&mut f, &w, t);
            for (i, x) in f.iter().enumerate() {
                let expected = w
                    .iter()
                    .filter(|a| a.0 == i && a.1 <= t && t < a.2)
                    .fold(1_f64, |p, a| p * a.3);
                assert_eq!(x.to_bits(), expected.to_bits());
            }
        }
        for n in 0..35 {
            let src: Vec<f64> = (0..n)
                .map(|i| [0., -0., f64::MIN_POSITIVE, 3.123, 1e25][i % 5])
                .collect();
            let mut out = vec![1.; n];
            for dt in [0., 0.625, 1.25, 1e-20] {
                budgets(&src, &mut out, dt);
                for (x, y) in src.iter().zip(&out) {
                    assert_eq!(y.to_bits(), (x * dt).to_bits());
                }
            }
        }
    }
}
