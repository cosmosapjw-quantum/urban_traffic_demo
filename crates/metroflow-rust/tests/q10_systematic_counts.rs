//! C03 Exact Systematic Integerization Tests (`q10_systematic_counts.rs`).
//! Tests `metroflow_rust::q10_systematic::{ExactDyadicSystematic, systematic_checked}` against
//! an independent exact integer `u128` reference `(2*c + S) / (2*S)` across all boundary cases.

use _metroflow_rust::q10_systematic::{systematic_checked, ExactDyadicSystematic};

/// Independent exact integer reference for dyadic fractions `k_i / 2^p` (`S = 1 << p`).
fn exact_integer_ref(numerators: &[u128], p: u32) -> Vec<u32> {
    let s: u128 = 1u128 << p;
    let two_s = 2 * s;
    let mut c = 0u128;
    let mut prev = 0u128;
    let mut out = Vec::with_capacity(numerators.len());
    for &k in numerators {
        c += k;
        let next = (2 * c + s) / two_s;
        out.push((next - prev) as u32);
        prev = next;
    }
    out
}

#[test]
fn c03_zero_half_integers_and_one_ulp_boundaries() {
    let below_half = f64::from_bits(0.5_f64.to_bits() - 1);
    let above_half = f64::from_bits(0.5_f64.to_bits() + 1);
    assert_eq!(systematic_checked(&[0.0]).unwrap(), vec![0]);
    assert_eq!(systematic_checked(&[below_half]).unwrap(), vec![0]);
    assert_eq!(systematic_checked(&[0.5]).unwrap(), vec![1]);
    assert_eq!(systematic_checked(&[above_half]).unwrap(), vec![1]);
    assert_eq!(systematic_checked(&[1.5]).unwrap(), vec![2]);
    assert_eq!(systematic_checked(&[2.5]).unwrap(), vec![3]);
    // 0.5 - 2^-54 followed by 2^-54 reaches exact 0.5 -> [0, 1].
    assert_eq!(
        systematic_checked(&[below_half, 2.0_f64.powi(-54)]).unwrap(),
        vec![0, 1]
    );
    // Repeated 0.5 sequence: exact alternating [1, 0, 1, 0, 1, 0].
    assert_eq!(
        systematic_checked(&[0.5, 0.5, 0.5, 0.5, 0.5, 0.5]).unwrap(),
        vec![1, 0, 1, 0, 1, 0]
    );
}

#[test]
fn c03_long_mixed_scales_and_subnormal_precision() {
    // Mix large 1e9 mass with tiny 2^-54 increments that Kahan/f64 completely drops!
    let tiny = 2.0_f64.powi(-54);
    let below_half = f64::from_bits(0.5_f64.to_bits() - 1);
    // 1_000_000_000.0 + (0.5 - 2^-54) -> floor(1e9 + 1 - 2^-54) = 1_000_000_000 -> step = 0!
    // Then + 2^-54 -> reaches exact 1e9 + 0.5 -> floor(1e9 + 1) = 1_000_000_001 -> step = 1!
    let seq = [1_000_000_000.0, below_half, tiny];
    assert_eq!(systematic_checked(&seq).unwrap(), vec![1_000_000_000, 0, 1]);

    // Subnormal 2^-1074 never rounds up (0.5 - 2^-54) across 1,000 additions.
    let sub = f64::from_bits(1);
    let mut s = ExactDyadicSystematic::new();
    assert_eq!(s.try_take(below_half).unwrap(), 0);
    for _ in 0..1000 {
        assert_eq!(s.try_take(sub).unwrap(), 0);
    }
    // Adding 2^-54 pushes cumulative sum strictly above 0.5 -> emits 1.
    assert_eq!(s.try_take(tiny).unwrap(), 1);
}

#[test]
fn c03_zero_mass_deletion_invariance() {
    let base = vec![0.125, 0.375, 0.25, 0.75, 0.125, 0.375, 1.25];
    let with_zeros = vec![
        0.0, 0.125, 0.0, 0.0, 0.375, 0.25, 0.0, 0.75, 0.125, 0.0, 0.375, 1.25, 0.0,
    ];
    let out_base = systematic_checked(&base).unwrap();
    let out_with_zeros = systematic_checked(&with_zeros).unwrap();
    let stripped: Vec<u32> = with_zeros
        .iter()
        .zip(out_with_zeros.iter())
        .filter_map(|(&m, &c)| if m == 0.0 { assert_eq!(c, 0); None } else { Some(c) })
        .collect();
    assert_eq!(out_base, stripped);
}

#[test]
fn c03_u32_boundary_and_fail_closed_rejections() {
    // u32::MAX exact allowed.
    assert_eq!(
        systematic_checked(&[u32::MAX as f64]).unwrap(),
        vec![u32::MAX]
    );
    // 2^32 MUST fail closed (no silent saturation to u32::MAX).
    assert!(systematic_checked(&[4_294_967_296.0]).is_err());
    // Negative, -0.0 (zero is allowed), NaN, +Inf, -Inf.
    assert_eq!(systematic_checked(&[-0.0]).unwrap(), vec![0]);
    assert!(systematic_checked(&[-1e-15]).is_err());
    assert!(systematic_checked(&[f64::NAN]).is_err());
    assert!(systematic_checked(&[f64::INFINITY]).is_err());
    assert!(systematic_checked(&[f64::NEG_INFINITY]).is_err());
}

#[test]
fn c03_matches_independent_integer_ref_and_strict_block_bound() {
    // 200 pseudo-random dyadic fractions k_i / 2^20; verify exact bit-for-bit equality
    // with `exact_integer_ref` AND strict `< 1` block bound across all O(n^2) contiguous blocks!
    let p = 20u32;
    let s: u128 = 1u128 << p;
    let mut state = 0x1234_5678_9abc_def0u64;
    let mut nums = Vec::with_capacity(200);
    let mut floats = Vec::with_capacity(200);
    for _ in 0..200 {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        let k = (state as u128) % (3 * s);
        nums.push(k);
        floats.push((k as f64) / (s as f64));
    }
    let got = systematic_checked(&floats).unwrap();
    let expected = exact_integer_ref(&nums, p);
    assert_eq!(got, expected);

    // Check strict `< 1` discrepancy on EVERY contiguous block [i, j) and `<= 1/2` grand total!
    let mut pref_c = vec![0u128; nums.len() + 1];
    let mut pref_n = vec![0u128; got.len() + 1];
    for idx in 0..nums.len() {
        pref_c[idx + 1] = pref_c[idx] + nums[idx];
        pref_n[idx + 1] = pref_n[idx] + got[idx] as u128;
    }
    let total_c = *pref_c.last().unwrap() as i128;
    let total_n = *pref_n.last().unwrap() as i128;
    assert!((2 * total_n * (s as i128) - 2 * total_c).abs() <= s as i128);

    for i in 0..nums.len() {
        for j in (i + 1)..=nums.len() {
            let block_c = (pref_c[j] - pref_c[i]) as i128;
            let block_n = (pref_n[j] - pref_n[i]) as i128;
            assert!(
                (block_n * (s as i128) - block_c).abs() < s as i128,
                "strict < 1 block bound violated on [{i}, {j})"
            );
        }
    }

    // Partition invariance check: splitting each k_i into two halves preserves grand total exactly.
    let mut split_floats = Vec::with_capacity(floats.len() * 2);
    for &x in &floats {
        split_floats.push(x * 0.5);
        split_floats.push(x * 0.5);
    }
    let split_got = systematic_checked(&split_floats).unwrap();
    let split_sum: u64 = split_got.iter().map(|&v| v as u64).sum();
    let orig_sum: u64 = got.iter().map(|&v| v as u64).sum();
    assert_eq!(split_sum, orig_sum);
}
