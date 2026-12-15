//! C03 Exact 1152-bit Binary-Rational (Dyadic) Systematic Integerization.
//!
//! Unifies `v1_qim_engine::systematic`, `v1_calendar::Systematic`, and control-side
//! calendar realization onto one exact contract matching Lean theorem
//! `MetroflowQimQ10.q10_r05_systematic_strict_block_bound`:
//! - Represents every finite non-negative IEEE-754 `f64` (`2^-1074 .. 2^1023`) with zero rounding error.
//! - Guarantees strict `< 1` unit discrepancy on every contiguous block and `<= 1/2` grand total.
//! - Fails closed (`CoreError::value`) on negative, `NaN`, `Inf`, or single-step `> u32::MAX`.

use crate::core_error::{CoreError, CoreResult};

/// Exact running accumulator for deterministic systematic integerization with offset `1/2`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExactDyadicSystematic {
    int_sum: u128,
    /// 18 * 64 = 1152 fractional bits: `frac[0]` MSB (bit 63) is `2^-1`, `frac[17]` LSB is `2^-1152`.
    /// Covers all IEEE-754 `f64` subnormals down to `2^-1074` with zero loss.
    frac: [u64; 18],
    prev: u128,
}

impl ExactDyadicSystematic {
    pub fn new() -> Self {
        Self::default()
    }

    /// Accumulates one exact binary-rational `f64` mass and returns `floor(C_i + 1/2) - floor(C_{i-1} + 1/2)`.
    /// Rejects negative, `NaN`, `Inf`, and step overflow (`> u32::MAX`) fail-closed.
    pub fn try_take(&mut self, x: f64) -> CoreResult<u32> {
        if !x.is_finite() {
            return Err(CoreError::value("exact systematic rejects non-finite mass (NaN/Inf)"));
        }
        if x < 0.0 {
            return Err(CoreError::value(format!(
                "exact systematic rejects negative mass: {x}"
            )));
        }
        if x > 0.0 {
            let bits = x.to_bits();
            let raw_exp = ((bits >> 52) & 0x7ff) as i32;
            let sig = bits & ((1u64 << 52) - 1);
            let (mant, exp2): (u64, i32) = if raw_exp == 0 {
                (sig, -1074)
            } else {
                ((1u64 << 52) | sig, raw_exp - 1023 - 52)
            };
            if exp2 >= 0 {
                let sh = exp2 as u32;
                if sh >= 128 || (mant as u128).leading_zeros() < sh {
                    return Err(CoreError::value("exact systematic integer accumulator overflow"));
                }
                self.int_sum = self
                    .int_sum
                    .checked_add((mant as u128) << sh)
                    .ok_or_else(|| CoreError::value("exact systematic integer accumulator overflow"))?;
            } else {
                let neg = (-exp2) as usize; // 1..=1074
                let int_part = if neg < 64 { (mant >> neg) as u128 } else { 0u128 };
                let frac_mant = if neg < 64 {
                    mant & ((1u64 << neg) - 1)
                } else {
                    mant
                };
                if int_part > 0 {
                    self.int_sum = self
                        .int_sum
                        .checked_add(int_part)
                        .ok_or_else(|| CoreError::value("exact systematic integer accumulator overflow"))?;
                }
                if frac_mant != 0 {
                    let w = (neg - 1) / 64; // 0..=16
                    let bit_in_word = 63 - ((neg - 1) % 64); // 0..=63
                    let shifted = (frac_mant as u128) << bit_in_word;
                    let lo = shifted as u64;
                    let hi = (shifted >> 64) as u64;
                    let (s0, c0) = self.frac[w].overflowing_add(lo);
                    self.frac[w] = s0;
                    let mut carry = (hi as u128) + u128::from(c0);
                    let mut idx = w;
                    while carry > 0 && idx > 0 {
                        idx -= 1;
                        let sum = (self.frac[idx] as u128) + carry;
                        self.frac[idx] = sum as u64;
                        carry = sum >> 64;
                    }
                    if carry > 0 {
                        self.int_sum = self
                            .int_sum
                            .checked_add(carry)
                            .ok_or_else(|| CoreError::value("exact systematic carry overflow"))?;
                    }
                }
            }
        }
        let next = self
            .int_sum
            .checked_add((self.frac[0] >> 63) as u128)
            .ok_or_else(|| CoreError::value("exact systematic cumulative count overflow"))?;
        let step = next - self.prev;
        if step > u32::MAX as u128 {
            return Err(CoreError::value(format!(
                "exact systematic step count {step} exceeds u32::MAX (no silent saturation)"
            )));
        }
        self.prev = next;
        Ok(step as u32)
    }

    pub fn cumulative_count(&self) -> u128 {
        self.prev
    }
}

/// Batch form of `ExactDyadicSystematic::try_take`, guaranteed bit-identical to running form.
pub fn systematic_checked(masses: &[f64]) -> CoreResult<Vec<u32>> {
    let mut acc = ExactDyadicSystematic::new();
    let mut out = Vec::with_capacity(masses.len());
    for &m in masses {
        out.push(acc.try_take(m)?);
    }
    Ok(out)
}
