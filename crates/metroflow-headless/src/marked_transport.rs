//! G05 research-only exact marked calendar and delayed footprint credits.
use serde::{Deserialize, Serialize};
pub type Result<T> = std::result::Result<T, String>;
pub const Q: u64 = 320;
pub const TICKS: u64 = 16;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Backend {
    Direct,
    Certified,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Work {
    pub calls: u64,
    pub divisions: u64,
    pub probe_divisions: u64,
    pub scan_visits: u64,
    pub partition_moves: u64,
    pub output_rows: u64,
    pub certified_rows: u64,
    pub stop_blocks: u64,
    pub focus_blocks: u64,
    pub fallback_rows: u64,
}
fn delay(num: u64, base: u64, v: u64) -> Result<u64> {
    if num == 0 || base == 0 || v == 0 {
        return Err("invalid positive readiness input".into());
    }
    let den = base
        .checked_mul(v)
        .ok_or("readiness denominator overflow")?;
    Ok(num.div_ceil(den))
}
pub fn schedule(v: &[u64], num: u64, base: u64, mode: Backend, w: &mut Work) -> Result<Vec<u64>> {
    if num == 0 || base == 0 || v.iter().any(|&x| x == 0 || base.checked_mul(x).is_none()) {
        return Err("invalid readiness input".into());
    }
    w.calls += 1;
    let mut out = vec![0; v.len()];
    let indices: Vec<_> = (0..v.len()).collect();
    let mut budget = 8;
    schedule_block(v, &indices, num, base, mode, 0, &mut budget, &mut out, w)?;
    Ok(out)
}
#[cfg(test)]
mod schedule_tests {
    use super::*;
    #[test]
    fn certificate_is_not_mean_speed() {
        let v = vec![5, 15, 5, 15, 5, 15, 5, 15, 5, 15, 5, 15, 5, 15, 5, 15];
        let mut w = Work::default();
        let expected: Vec<_> = v.iter().map(|x| 1600u64.div_ceil(*x)).collect();
        assert_eq!(
            schedule(&v, 1600, 1, Backend::Certified, &mut w).unwrap(),
            expected
        );
        assert!(w.focus_blocks > 0);
    }
}

#[allow(clippy::too_many_arguments)]
fn schedule_block(
    v: &[u64],
    ids: &[usize],
    num: u64,
    base: u64,
    mode: Backend,
    depth: u32,
    budget: &mut u64,
    out: &mut [u64],
    w: &mut Work,
) -> Result<()> {
    if ids.is_empty() {
        return Ok(());
    }
    if mode == Backend::Certified && ids.len() > 4 && *budget >= 2 && depth <= 4 {
        let (mut lo, mut hi) = (u64::MAX, 0);
        for &i in ids {
            lo = lo.min(v[i]);
            hi = hi.max(v[i]);
            w.scan_visits += 1;
        }
        let a = delay(num, base, lo)?;
        w.divisions += 1;
        w.probe_divisions += 1;
        *budget -= 1;
        let b = if hi == lo {
            a
        } else {
            w.divisions += 1;
            w.probe_divisions += 1;
            *budget -= 1;
            delay(num, base, hi)?
        };
        if a == b {
            for &i in ids {
                out[i] = a;
            }
            w.output_rows += ids.len() as u64;
            w.certified_rows += ids.len() as u64;
            w.stop_blocks += 1;
            return Ok(());
        }
        if ids.len() >= 16 && depth < 4 && *budget >= 2 {
            let mid = lo + (hi - lo) / 2;
            let (mut left, mut right) = (Vec::new(), Vec::new());
            for &i in ids {
                if v[i] <= mid {
                    left.push(i)
                } else {
                    right.push(i)
                }
                w.partition_moves += 1;
            }
            if left.is_empty() || right.is_empty() {
                return Err("nonshrinking partition".into());
            }
            w.focus_blocks += 1;
            schedule_block(v, &left, num, base, mode, depth + 1, budget, out, w)?;
            return schedule_block(v, &right, num, base, mode, depth + 1, budget, out, w);
        }
    }
    for &i in ids {
        out[i] = delay(num, base, v[i])?;
        w.divisions += 1;
        w.output_rows += 1;
    }
    if mode == Backend::Certified {
        w.fallback_rows += ids.len() as u64;
    }
    Ok(())
}

#[cfg(test)]
mod reserve_tests {
    use super::*;
    #[test]
    fn uniform_certified_and_budget() {
        let v = vec![10; 256];
        let mut w = Work::default();
        assert_eq!(
            schedule(&v, 1600, 1, Backend::Certified, &mut w).unwrap(),
            vec![160; 256]
        );
        assert_eq!(w.divisions, 1);
        assert_eq!(w.certified_rows, 256);
        let v: Vec<_> = (0..256).map(|i| 1 + i % 31).collect();
        let mut a = Work::default();
        let mut b = Work::default();
        assert_eq!(
            schedule(&v, 1600, 1, Backend::Direct, &mut a).unwrap(),
            schedule(&v, 1600, 1, Backend::Certified, &mut b).unwrap()
        );
        assert!(b.divisions <= 256 + 8 && b.probe_divisions <= 8);
        assert_eq!(b.output_rows, 256);
        assert!(schedule(&[0], 1600, 1, Backend::Certified, &mut b).is_err());
    }
}
