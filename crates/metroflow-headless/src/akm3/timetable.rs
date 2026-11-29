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

use std::collections::{BTreeMap, BTreeSet};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Connection {
    pub id: String,
    pub vehicle: String,
    pub from: String,
    pub to: String,
    pub depart: u64,
    pub scheduled_arrive: u64,
    pub arrive: u64,
    pub seat_q: u64,
    pub cargo_g: u64,
    pub path: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Fleet {
    pub vehicle: String,
    pub initial_stop: String,
    pub final_stop: String,
    pub runs: usize,
}
fn validate_fleet(runs: &[Connection]) -> Result<Vec<Fleet>> {
    let mut ids = BTreeSet::new();
    let mut fleets = BTreeMap::<&str, Vec<&Connection>>::new();
    for r in runs {
        if !ids.insert(&r.id)
            || r.id.is_empty()
            || r.vehicle.is_empty()
            || r.from == r.to
            || r.path.is_empty()
            || r.depart >= r.scheduled_arrive
            || r.scheduled_arrive > r.arrive
            || r.arrive > DAY
            || r.seat_q > 0 && r.cargo_g > 0
        {
            return Err("invalid connection identity, time or units".into());
        }
        fleets.entry(&r.vehicle).or_default().push(r);
    }
    let mut out = Vec::new();
    for (vehicle, mut rs) in fleets {
        rs.sort_by_key(|r| (r.depart, &r.id));
        for ab in rs.windows(2) {
            if ab[0].to != ab[1].from || !transfer(ab[0].arrive, ab[1].depart) {
                return Err(format!("fleet discontinuity {vehicle}"));
            }
        }
        out.push(Fleet {
            vehicle: vehicle.into(),
            initial_stop: rs[0].from.clone(),
            final_stop: rs.last().unwrap().to.clone(),
            runs: rs.len(),
        });
    }
    Ok(out)
}
fn connection_pair(a: &Connection, b: &Connection) -> bool {
    a.to == b.from && transfer(a.arrive, b.depart)
}
fn ticks(s: u64) -> Result<u64> {
    s.checked_mul(HZ).ok_or_else(|| "clock overflow".into())
}
fn readiness(
    c: &Cohort,
    rs: &[Connection],
    dwell_s: u64,
) -> Result<(Eligible, Option<u64>, Option<u64>)> {
    if ![2, 4].contains(&rs.len()) || rs[0].from != c.origin || rs[1].to != c.destination {
        return Err("wrong outward path".into());
    }
    let start = ticks(
        c.outward[1]
            .checked_add(c.origin_access_s)
            .ok_or("access overflow")?,
    )?;
    let out_end = rs[1]
        .arrive
        .checked_add(ticks(c.destination_access_s)?)
        .ok_or("arrival overflow")?;
    let outbound = start <= rs[0].depart && connection_pair(&rs[0], &rs[1]) && out_end <= DAY;
    if rs.len() == 2 {
        return Ok((
            Eligible {
                id: c.id,
                mass: c.mass_q,
                outbound,
                full: false,
            },
            outbound.then_some(out_end),
            None,
        ));
    }
    if rs[2].from != c.destination || rs[3].to != c.origin {
        return Err("wrong return path".into());
    }
    let ready = ticks(c.home[1])?
        .max(
            out_end
                .checked_add(ticks(dwell_s)?.max(1))
                .ok_or("parent overflow")?,
        )
        .checked_add(ticks(c.destination_access_s)?)
        .ok_or("return access overflow")?;
    let final_end = rs[3]
        .arrive
        .checked_add(ticks(c.origin_access_s)?)
        .ok_or("final access overflow")?;
    let full = outbound
        && ready <= rs[2].depart
        && rs[2].depart > out_end
        && connection_pair(&rs[2], &rs[3])
        && final_end <= DAY;
    Ok((
        Eligible {
            id: c.id,
            mass: c.mass_q,
            outbound,
            full,
        },
        outbound.then_some(out_end),
        full.then_some(final_end),
    ))
}
#[cfg(test)]
mod event_tests {
    use super::*;
    fn run(id: &str, from: &str, to: &str, dep: u64, arr: u64) -> Connection {
        Connection {
            id: id.into(),
            vehicle: "v".into(),
            from: from.into(),
            to: to.into(),
            depart: dep,
            scheduled_arrive: arr,
            arrive: arr,
            seat_q: Q,
            cargo_g: 0,
            path: vec!["arc".into()],
        }
    }
    #[test]
    fn vehicle_reuse_requires_location_and_turnaround() {
        let a = run("a", "x", "h", 0, 1000);
        let mut b = run("b", "h", "x", 1160, 1500);
        assert_eq!(validate_fleet(&[a.clone(), b.clone()]).unwrap()[0].runs, 2);
        b.depart = 1159;
        assert!(validate_fleet(&[a.clone(), b.clone()]).is_err());
        b.depart = 1160;
        b.from = "z".into();
        assert!(validate_fleet(&[a, b]).is_err());
    }
    #[test]
    fn same_stop_and_strict_lag() {
        let a = run("a", "x", "h", 0, 1000);
        assert!(connection_pair(&a, &run("b", "h", "z", 1160, 1500)));
        assert!(!connection_pair(&a, &run("c", "z", "x", 1160, 1500)));
    }
}

use crate::service_feasibility::Od;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Lookup {
    Scan,
    Indexed,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Work {
    pub inspected: usize,
    pub matched_entries: usize,
}
/// Group only declared ODs; preserve source cohort order.
fn gather<'a>(cs: &'a [Cohort], ods: &[Od], mode: Lookup) -> Result<(Vec<Vec<&'a Cohort>>, Work)> {
    let mut lookup = BTreeMap::<(&str, &str), usize>::new();
    for (j, (o, d)) in ods.iter().enumerate() {
        if lookup.insert((o.as_str(), d.as_str()), j).is_some() {
            return Err("duplicate group".into());
        }
    }
    let mut out = vec![Vec::new(); ods.len()];
    let mut work = Work {
        inspected: 0,
        matched_entries: 0,
    };
    match mode {
        Lookup::Scan => {
            for (j, (o, d)) in ods.iter().enumerate() {
                for c in cs {
                    work.inspected += 1;
                    if !c.intrazonal && &c.origin == o && &c.destination == d {
                        out[j].push(c);
                        work.matched_entries += 1;
                    }
                }
            }
        }
        Lookup::Indexed => {
            for c in cs {
                work.inspected += 1;
                if !c.intrazonal {
                    if let Some(&j) = lookup.get(&(c.origin.as_str(), c.destination.as_str())) {
                        out[j].push(c);
                        work.matched_entries += 1;
                    }
                }
            }
        }
    }
    Ok((out, work))
}
#[cfg(test)]
mod grouping_tests {
    use super::*;
    #[test]
    fn index_preserves_exact_original_cohort_order() {
        let make = |id, origin: &str, destination: &str, intrazonal| Cohort {
            id,
            origin: origin.into(),
            destination: destination.into(),
            purpose: "test".into(),
            mass_q: 1,
            outward: [0, 1],
            home: [2, 3],
            out_ready_s: 1,
            home_ready_s: 3,
            origin_access_s: 0,
            destination_access_s: 0,
            intrazonal,
        };
        let cs = [
            make(0, "a", "b", false),
            make(1, "b", "a", false),
            make(2, "a", "b", true),
            make(3, "a", "b", false),
        ];
        let ods = vec![("a".into(), "b".into()), ("b".into(), "a".into())];
        let (a, aw) = gather(&cs, &ods, Lookup::Scan).unwrap();
        let (b, bw) = gather(&cs, &ods, Lookup::Indexed).unwrap();
        let ids = |x: Vec<Vec<&Cohort>>| {
            x.iter()
                .map(|v| v.iter().map(|r| r.id).collect::<Vec<_>>())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(a), ids(b));
        assert_eq!(aw.inspected, 8);
        assert_eq!(bw.inspected, 4);
        assert_eq!(bw.matched_entries, 3);
    }
}
