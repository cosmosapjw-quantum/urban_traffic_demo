//! Audit of documented move windows only. This program reads no simulation output.
use std::num::NonZeroU64;
const START: u64 = 620544;
const END: u64 = 649350;
const CAP: u64 = 4096;
const REPORTED: [u64; 4] = [620544, 624640, 628736, 632832];
type Window = (u64, u64);
fn cover(start: u64, end: u64, windows: &[Window]) -> Result<u64, &'static str> {
    if start >= end {
        return Err("invalid target");
    }
    let mut next = start;
    for &(s, n) in windows {
        if n == 0 || n > CAP {
            return Err("invalid width");
        }
        if s != next {
            return Err("gap or overlap");
        }
        next = s.checked_add(n).ok_or("sequence overflow")?;
        if next > end {
            return Err("past target");
        }
    }
    Ok(next)
}
fn plan(start: u64, end: u64, cap: NonZeroU64) -> Result<Vec<Window>, &'static str> {
    if start >= end || cap.get() > CAP {
        return Err("invalid request");
    }
    let mut p = start;
    let mut out = vec![];
    while p < end {
        let n = (end - p).min(cap.get());
        out.push((p, n));
        p += n;
    }
    Ok(out)
}
fn fits(total: f64, used: f64, required: f64) -> Result<bool, &'static str> {
    if ![total, used, required].iter().all(|v| v.is_finite())
        || total < used
        || used < 0.
        || required <= 0.
    {
        return Err("invalid lengths");
    }
    Ok(total - used >= required)
}
fn main() -> Result<(), &'static str> {
    let prior = REPORTED.map(|s| (s, CAP));
    let p = cover(START, END, &prior)?;
    let mut all = prior.to_vec();
    all.extend(plan(p, END, NonZeroU64::new(CAP).unwrap())?);
    assert_eq!(cover(START, END, &all)?, END);
    println!(
        "planned_only=true target=[{START},{END}) covered_to={p} uncovered={} windows={}",
        END - p,
        all.len()
    );
    for (i, (s, n)) in all.iter().enumerate() {
        println!(
            "{} moves:{s}:{n}",
            if i < prior.len() {
                "reported"
            } else {
                "additional"
            }
        );
    }
    let (storage, used, car, bus) = (19.592083455756747, 10., 5., 12.);
    let before = fits(storage, used, bus)?;
    let after = fits(storage, used + car, bus)?;
    println!("length_only before_m={:.9} after_m={:.9} bus_fit_before={before} bus_fit_after={after} first_cause_verified=false",storage-used,storage-used-car);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_prefix() {
        let p = cover(START, END, &REPORTED.map(|s| (s, CAP))).unwrap();
        assert_eq!((p, END - p), (636928, 12422));
    }
    #[test]
    fn new_suffix() {
        let v = plan(636928, END, NonZeroU64::new(CAP).unwrap()).unwrap();
        assert_eq!(
            v,
            [
                (636928, 4096),
                (641024, 4096),
                (645120, 4096),
                (649216, 134)
            ]
        );
        assert_eq!(cover(636928, END, &v), Ok(END));
    }
    #[test]
    fn malformed() {
        for w in [
            &[(0, 1), (2, 1)][..],
            &[(0, 2), (1, 1)],
            &[(0, 0)],
            &[(0, 4097)],
            &[(0, 5)],
        ] {
            assert!(cover(0, 4, w).is_err());
        }
        assert!(cover(u64::MAX - 1, u64::MAX, &[(u64::MAX - 1, 2)]).is_err());
    }
    #[test]
    fn boundaries() {
        for len in [1, 4095, 4096, 4097, 8192, 8193] {
            let a = u64::MAX - len;
            let p = plan(a, u64::MAX, NonZeroU64::new(CAP).unwrap()).unwrap();
            assert_eq!(cover(a, u64::MAX, &p), Ok(u64::MAX));
        }
    }
    #[test]
    fn capacity() {
        let m = 19.592083455756747;
        assert_eq!(fits(m, 10., 12.), Ok(false));
        assert_eq!(fits(m, 15., 12.), Ok(false));
        assert_eq!(fits(22., 10., 12.), Ok(true));
        assert!(fits(f64::NAN, 0., 12.).is_err());
    }
}
