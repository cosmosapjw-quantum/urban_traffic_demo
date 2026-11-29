//! K06 fixed-chain timetable certificate. All clocks in integer 1/32 s ticks.
use crate::service_feasibility::{Cohort, Result, Q};
use serde::{Deserialize, Serialize};
const HZ: u64 = 32;
const DAY: u64 = 86400 * HZ;
const CHANGE: u64 = 5 * HZ;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Eligible {
    pub id: u64,
    pub mass: u64,
    pub outbound: bool,
    pub full: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cut {
    pub outbound_eligible_q: u64,
    pub full_eligible_q: u64,
    pub outbound_upper_q: u64,
    pub full_cut_q: u64,
    pub assigned: Vec<(u64, u64)>,
}
fn sum(xs: impl IntoIterator<Item = u64>) -> Result<u64> {
    xs.into_iter().try_fold(0u64, |a, b| {
        a.checked_add(b).ok_or_else(|| "mass overflow".into())
    })
}
fn cut(rows: &[Eligible], capacity: [u64; 4]) -> Result<Cut> {
    let out = sum(rows.iter().filter(|x| x.outbound).map(|x| x.mass))?;
    let full = sum(rows.iter().filter(|x| x.full).map(|x| x.mass))?;
    if rows.iter().any(|x| x.full && !x.outbound) {
        return Err("full chain without outward".into());
    }
    let bound = full.min(*capacity.iter().min().unwrap());
    let mut remaining = bound;
    let mut assigned = Vec::new();
    for r in rows.iter().filter(|r| r.full) {
        let x = r.mass.min(remaining);
        if x > 0 {
            assigned.push((r.id, x));
            remaining -= x;
        }
    }
    if remaining != 0 {
        return Err("cut construction incomplete".into());
    }
    Ok(Cut {
        outbound_eligible_q: out,
        full_eligible_q: full,
        outbound_upper_q: out.min(capacity[0]).min(capacity[1]),
        full_cut_q: bound,
        assigned,
    })
}
fn transfer(arrive: u64, depart: u64) -> bool {
    arrive < depart && depart - arrive >= CHANGE
}
#[cfg(test)]
mod cuts {
    use super::*;
    #[test]
    fn fixed_cut_matches_exact_and_out_only() {
        let rows = [
            Eligible {
                id: 1,
                mass: 8,
                outbound: true,
                full: true,
            },
            Eligible {
                id: 2,
                mass: 7,
                outbound: true,
                full: false,
            },
            Eligible {
                id: 3,
                mass: 5,
                outbound: true,
                full: true,
            },
        ];
        let c = cut(&rows, [20, 10, 9, 8]).unwrap();
        assert_eq!(c.full_cut_q, 8);
        assert_eq!(c.assigned, vec![(1, 8)]);
        assert_eq!(c.outbound_upper_q, 10);
        assert_eq!(cut(&rows, [20, 10, 0, 0]).unwrap().full_cut_q, 0);
    }
    #[test]
    fn minimum_change_rejects_too_tight() {
        assert!(!transfer(1000, 1159));
        assert!(transfer(1000, 1160));
        assert!(!transfer(1000, 1000));
    }
}
