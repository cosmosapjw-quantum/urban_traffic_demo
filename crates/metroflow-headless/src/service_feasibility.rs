//! G06 static service certificate. No transport ticks or production fleet mutation.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
pub type Result<T> = std::result::Result<T, String>;
pub const Q: u64 = 16_000_000_000;
pub type Od = (String, String);
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Demand {
    pub ready_s: u64,
    pub mass_q: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Slot {
    pub id: String,
    pub departure_s: u64,
    pub capacity_q: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Allocation {
    pub id: String,
    pub departure_s: u64,
    pub capacity_q: u64,
    pub served_q: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Cut {
    pub demand_q: u64,
    pub capacity_q: u64,
    pub served_q: u64,
    pub unserved_q: u64,
    pub unused_capacity_q: u64,
    pub cut_after_s: Option<u64>,
    pub cut_early_demand_q: u64,
    pub cut_late_capacity_q: u64,
    pub cut_q: u64,
    pub allocations: Vec<Allocation>,
}
fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or_else(|| "mass overflow".into())
}
fn sum(xs: impl IntoIterator<Item = u64>) -> Result<u64> {
    xs.into_iter().try_fold(0, add)
}
pub fn suffix_certificate(demand: &[Demand], slots: &[Slot]) -> Result<Cut> {
    let mut d = demand.to_vec();
    d.sort_by_key(|x| x.ready_s);
    let mut s = slots.to_vec();
    s.sort_by(|a, b| a.departure_s.cmp(&b.departure_s).then(a.id.cmp(&b.id)));
    if s.iter().map(|x| &x.id).collect::<BTreeSet<_>>().len() != s.len() {
        return Err("duplicate run identity".into());
    }
    let total = sum(d.iter().map(|x| x.mass_q))?;
    let capacity = sum(s.iter().map(|x| x.capacity_q))?;
    let (mut i, mut waiting, mut served, mut last_unused) = (0usize, 0u64, 0u64, None);
    let mut allocations = Vec::new();
    for slot in &s {
        while i < d.len() && d[i].ready_s <= slot.departure_s {
            waiting = add(waiting, d[i].mass_q)?;
            i += 1;
        }
        let n = waiting.min(slot.capacity_q);
        waiting -= n;
        served = add(served, n)?;
        if n < slot.capacity_q {
            last_unused = Some(slot.departure_s);
        }
        allocations.push(Allocation {
            id: slot.id.clone(),
            departure_s: slot.departure_s,
            capacity_q: slot.capacity_q,
            served_q: n,
        });
    }
    let early = if let Some(t) = last_unused {
        sum(d.iter().filter(|x| x.ready_s <= t).map(|x| x.mass_q))?
    } else {
        0
    };
    let late = if let Some(t) = last_unused {
        sum(s.iter().filter(|x| x.departure_s > t).map(|x| x.capacity_q))?
    } else {
        capacity
    };
    let cut = add(early, late)?;
    if cut != served || served > total || served > capacity {
        return Err("cut certificate mismatch".into());
    }
    Ok(Cut {
        demand_q: total,
        capacity_q: capacity,
        served_q: served,
        unserved_q: total - served,
        unused_capacity_q: capacity - served,
        cut_after_s: last_unused,
        cut_early_demand_q: early,
        cut_late_capacity_q: late,
        cut_q: cut,
        allocations,
    })
}
#[cfg(test)]
mod cut_tests {
    use super::*;
    #[test]
    fn suffix_cut_is_constructive_and_sharp() {
        let d = [3, 4, 6]
            .into_iter()
            .enumerate()
            .map(|(i, m)| Demand {
                ready_s: i as u64,
                mass_q: m,
            })
            .collect::<Vec<_>>();
        let s = [4, 3, 2]
            .into_iter()
            .enumerate()
            .map(|(i, m)| Slot {
                id: i.to_string(),
                departure_s: i as u64,
                capacity_q: m,
            })
            .collect::<Vec<_>>();
        let c = suffix_certificate(&d, &s).unwrap();
        assert_eq!((c.served_q, c.cut_q, c.cut_after_s), (8, 8, Some(0)));
        assert_eq!(c.unserved_q, 5);
    }
}
