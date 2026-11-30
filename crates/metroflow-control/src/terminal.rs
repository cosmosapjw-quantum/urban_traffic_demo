//! AKM3 terminal scientific synthesis. No physical solver or release action.
use crate::{require, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub const Q: u64 = 16_000_000_000;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    pub source_q: u64,
    pub supported_q: u64,
    pub unsupported_q: u64,
    pub completed_q: u64,
    pub active_q: u64,
    pub pending_q: u64,
    pub unreleased_q: u64,
    pub completed_chain_q: u64,
}
fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or("integer ledger overflow".into())
}
impl Ledger {
    pub fn check(&self) -> Result<()> {
        require(
            add(self.supported_q, self.unsupported_q)? == self.source_q,
            "source partition",
        )?;
        require(
            add(
                add(self.completed_q, self.active_q)?,
                add(self.pending_q, self.unreleased_q)?,
            )? == self.supported_q,
            "supported partition",
        )?;
        require(
            self.completed_chain_q <= self.completed_q / 2,
            "chain mass exceeds completed two-leg support",
        )
    }
    pub fn merge(&self, b: &Self) -> Result<Self> {
        self.check()?;
        b.check()?;
        let r = Self {
            source_q: add(self.source_q, b.source_q)?,
            supported_q: add(self.supported_q, b.supported_q)?,
            unsupported_q: add(self.unsupported_q, b.unsupported_q)?,
            completed_q: add(self.completed_q, b.completed_q)?,
            active_q: add(self.active_q, b.active_q)?,
            pending_q: add(self.pending_q, b.pending_q)?,
            unreleased_q: add(self.unreleased_q, b.unreleased_q)?,
            completed_chain_q: add(self.completed_chain_q, b.completed_chain_q)?,
        };
        r.check()?;
        Ok(r)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DayKey {
    pub source_sha: String,
    pub city: String,
    pub schedule: String,
    pub input_sha: String,
    pub model: String,
    pub horizon_s: u64,
}
pub fn unique_days(keys: &[DayKey]) -> Result<usize> {
    let mut exact = BTreeSet::new();
    let mut sources = BTreeSet::new();
    for k in keys {
        require(
            k.horizon_s == 86400
                && exact.insert(k)
                && sources.insert((&k.source_sha, &k.city, &k.schedule)),
            "duplicate or non-day source",
        )?;
    }
    Ok(exact.len())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row() -> Ledger {
        Ledger {
            source_q: 10,
            supported_q: 7,
            unsupported_q: 3,
            completed_q: 4,
            active_q: 1,
            pending_q: 1,
            unreleased_q: 1,
            completed_chain_q: 2,
        }
    }
    #[test]
    fn exact_partitions_and_merge() {
        let a = row();
        assert!(a.check().is_ok());
        assert_eq!(a.merge(&a).unwrap().source_q, 20);
        let mut b = a;
        b.unsupported_q = 2;
        assert!(b.check().is_err());
        b = a;
        b.completed_chain_q = 3;
        assert!(b.check().is_err());
        let max = Ledger {
            source_q: u64::MAX,
            unsupported_q: u64::MAX,
            ..Ledger::default()
        };
        assert!(max.check().is_ok());
        assert!(max.merge(&a).is_err());
        assert!(Ledger::default().check().is_ok());
    }
    #[test]
    fn distinct_source_days_not_cumulative_counts() {
        let a = DayKey {
            source_sha: "a".into(),
            city: "c".into(),
            schedule: "s".into(),
            input_sha: "i".into(),
            model: "m".into(),
            horizon_s: 86400,
        };
        assert_eq!(unique_days(&[a.clone()]).unwrap(), 1);
        let mut b = a.clone();
        b.model = "other".into();
        assert!(unique_days(&[a.clone(), b]).is_err());
        let mut b = a.clone();
        b.source_sha = "b".into();
        b.horizon_s = 28800;
        assert!(unique_days(&[a, b]).is_err());
    }
}
