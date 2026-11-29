//! K07 mesoscopic footprint flow and indivisible carrier manifests.
use crate::akm3::finite_volume::{Delay, HistoryMode, BASE_TICKS, RANK_PER_M};
use crate::akm3::owner_checkpoint::{append, take, Representation, Span};
use crate::marked_transport::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
const HZ: u64 = BASE_TICKS;
const CHANGE: u64 = 5 * HZ;
const Q: u64 = 16_000_000_000;
pub const ID: &str = "akm3-k07-carrier-manifest-rank-v0";
fn terminal(delivered: u64, rank: u64) -> Result<bool> {
    if delivered > rank || rank == 0 {
        return Err("terminal rank outside domain".into());
    }
    Ok(delivered == rank)
}
fn next_ready(profile: u64, actual: u64, dwell: u64, access: u64) -> Result<u64> {
    profile
        .max(
            actual
                .checked_add(dwell.max(1))
                .ok_or("parent clock overflow")?,
        )
        .checked_add(access)
        .ok_or("access clock overflow".into())
}
#[cfg(test)]
mod terminal_tests {
    use super::*;
    #[test]
    fn partial_rank_cannot_release_manifest() {
        assert!(!terminal(799, 800).unwrap());
        assert!(terminal(800, 800).unwrap());
        assert!(terminal(801, 800).is_err());
    }
    #[test]
    fn readiness_uses_actual_not_prediction() {
        assert_eq!(next_ready(10, 30, 5, 2).unwrap(), 37);
        assert_eq!(next_ready(10, 30, 0, 0).unwrap(), 31);
    }
}
