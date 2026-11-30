//! K14 evidence types. No simulation, calibration, or release action.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub type Result<T> = std::result::Result<T, String>;
pub const CASES: [&str; 3] = [
    "river_weekday_s17",
    "coastal_weekend_s41",
    "valley_weekday_s7",
];
pub const DAY: u64 = 86400;
pub const RSS: u64 = 8 * 1024u64.pow(3);
pub const ACCOUNT: u64 = 6 * 1024u64.pow(3);
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lineage {
    OriginalNative,
    WeightedResearch,
    AdaptiveResearch,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DayEvidence {
    pub case: String,
    pub repeat: u8,
    pub lineage: Lineage,
    pub source_bound: bool,
    pub executable_bound: bool,
    pub step_s: f64,
    pub start_s: u64,
    pub end_s: u64,
    pub observed_ticks: u64,
    pub wall_s: f64,
    pub peak_rss: u64,
    pub address_cap: u64,
    pub accounting_cap: u64,
    pub executed: bool,
    pub ledger_checked: bool,
    pub independent_reload: bool,
}
/// Necessary evidence predicate, not release approval. Booleans are established
/// by the trusted native reader, not accepted as a product-release token.
pub fn eligible(r: &DayEvidence) -> bool {
    CASES.contains(&r.case.as_str())
        && r.repeat < 3
        && r.lineage == Lineage::OriginalNative
        && r.source_bound
        && r.executable_bound
        && r.step_s == 10.
        && r.start_s == 0
        && r.end_s == DAY
        && r.observed_ticks == 8640
        && r.wall_s.is_finite()
        && r.wall_s > 0.
        && r.wall_s <= 7200.
        && r.peak_rss > 0
        && r.peak_rss <= RSS
        && r.address_cap > 0
        && r.address_cap <= RSS
        && r.accounting_cap == ACCOUNT
        && r.executed
        && r.ledger_checked
        && r.independent_reload
}
pub fn count_days(rows: &[DayEvidence]) -> Result<usize> {
    let mut seen = BTreeSet::new();
    let mut count = 0;
    for r in rows {
        if !CASES.contains(&r.case.as_str()) || r.repeat >= 3 || !seen.insert((&r.case, r.repeat)) {
            return Err("unknown or repeated original slot".into());
        }
        count += usize::from(eligible(r));
    }
    Ok(count)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn full() -> DayEvidence {
        DayEvidence {
            case: CASES[0].into(),
            repeat: 0,
            lineage: Lineage::OriginalNative,
            source_bound: true,
            executable_bound: true,
            step_s: 10.,
            start_s: 0,
            end_s: DAY,
            observed_ticks: 8640,
            wall_s: 1.,
            peak_rss: 1,
            address_cap: RSS,
            accounting_cap: ACCOUNT,
            executed: true,
            ledger_checked: true,
            independent_reload: true,
        }
    }
    #[test]
    fn exact_original_slot_and_nontransfer() {
        let a = full();
        assert!(eligible(&a));
        assert_eq!(count_days(&[a.clone()]).unwrap(), 1);
        let mut b = a.clone();
        b.lineage = Lineage::WeightedResearch;
        b.step_s = 0.125;
        assert!(!eligible(&b));
        assert_eq!(count_days(&[b]).unwrap(), 0);
        let mut b = a.clone();
        b.end_s = 25750;
        b.observed_ticks = 2575;
        assert!(!eligible(&b));
        let mut b = a.clone();
        b.wall_s = f64::NAN;
        assert!(!eligible(&b));
        let mut b = a.clone();
        b.accounting_cap = ACCOUNT + 1;
        assert!(!eligible(&b));
        let mut b = a.clone();
        b.peak_rss = 0;
        assert!(!eligible(&b));
        let mut b = a.clone();
        b.independent_reload = false;
        assert!(!eligible(&b));
        assert!(count_days(&[a.clone(), a]).is_err());
    }
}
