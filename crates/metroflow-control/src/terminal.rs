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

use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Component, Path, PathBuf},
};
const DIR: &str = "artifacts/akm3_k15_terminal_synthesis_20261130";
const LOCK_SHA: &str = "a75614bf459634515da5a619965a04f9f291410bf55bd909e465406b809b372e";
const PARENT: &str = "c1ad60e01d11d1be1cbeb67243b14ad687e7433e";
const INV_SHA: &str = "92b8bbe24557bfe7754eff7bbd7c36875772a03663bb6f92696cddbca1e27c30";
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Pin {
    path: String,
    sha256: String,
    bytes: u64,
    origin: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NodePin {
    id: String,
    status: String,
    attempts: u64,
    path: String,
    sha256: String,
}
#[derive(Clone, Debug, Deserialize)]
struct Lock {
    schema: String,
    parent_commit: String,
    nodes: Vec<NodePin>,
    files: Vec<Pin>,
}
fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn valid_sha(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn bound_path(root: &Path, p: &str) -> Result<PathBuf> {
    let q = Path::new(p);
    require(
        !p.is_empty() && q.components().all(|c| matches!(c, Component::Normal(_))),
        "unsafe evidence relative path",
    )?;
    let q = root.join(q);
    let resolved = q.canonicalize().map_err(error)?;
    require(
        resolved.starts_with(root) && q == resolved && resolved.is_file(),
        "evidence must be a regular path within root",
    )?;
    Ok(resolved)
}
fn pin_bytes(root: &Path, p: &Pin, memory: bool) -> Result<()> {
    let q = bound_path(root, &p.path)?;
    require(
        valid_sha(&p.sha256) && fs::metadata(&q).map_err(error)?.len() == p.bytes,
        "evidence byte length or digest format",
    )?;
    let h = if memory {
        crate::sha(&fs::read(&q).map_err(error)?)
    } else {
        crate::file_sha(&q)?
    };
    require(h == p.sha256, &format!("evidence SHA mismatch: {}", p.path))
}
fn read_exact_json(root: &Path, p: &str, h: &str) -> Result<Value> {
    let q = bound_path(root, p)?;
    require(
        fs::metadata(&q).map_err(error)?.len() <= 32 * 1024 * 1024,
        "JSON read cap",
    )?;
    let b = fs::read(q).map_err(error)?;
    require(crate::sha(&b) == h, &format!("JSON SHA mismatch: {p}"))?;
    serde_json::from_slice(&b).map_err(error)
}
struct Evidence {
    root: PathBuf,
    lock: Lock,
    index: BTreeMap<String, Pin>,
    receipts: Vec<Value>,
    bytes: u64,
}
impl Evidence {
    fn read(&self, p: &str) -> Result<Value> {
        let pin = self
            .index
            .get(p)
            .ok_or_else(|| format!("unregistered evidence: {p}"))?;
        read_exact_json(&self.root, p, &pin.sha256)
    }
}
fn load_evidence(root: &Path, memory: bool) -> Result<Evidence> {
    let root = root.canonicalize().map_err(error)?;
    let v = read_exact_json(&root, &format!("{DIR}/R01_LOCK.json"), LOCK_SHA)?;
    let lock: Lock = serde_json::from_value(v).map_err(error)?;
    require(
        lock.schema == "metroflow_akm3_k15_lock_v1"
            && lock.parent_commit == PARENT
            && lock.nodes.len() == 15
            && lock.files.len() == 417,
        "terminal lock identity",
    )?;
    let mut index = BTreeMap::new();
    let mut bytes = 0u64;
    for p in &lock.files {
        require(
            index.insert(p.path.clone(), p.clone()).is_none(),
            "duplicate evidence pin",
        )?;
        bytes = add(bytes, p.bytes)?;
        pin_bytes(&root, p, memory)?;
    }
    require(bytes == 662968728, "registered evidence byte census")?;
    let mut e = Evidence {
        root,
        lock,
        index,
        receipts: Vec::new(),
        bytes,
    };
    let parent = e.read(&format!("{DIR}/R01_parent_plan.json"))?;
    let current = crate::read_json(&e.root.join("docs/akm3/PLAN.json"))?;
    let mut normalized = current.clone();
    normalized["nodes"][15] = parent["nodes"][15].clone();
    require(normalized == parent, "protected predecessor plan differs")?;
    let p = crate::plan::load(&e.root)?;
    let v = crate::plan::validate(&p, &e.root)?;
    require(
        v["release_accepted"] == false
            && v["automatic_restart"] == false
            && (p.nodes[15].status == "PLANNED" || p.nodes[15].status == "VERIFIED_SCOPED"),
        "K15 plan scope",
    )?;
    let mut rows = Vec::new();
    for (i, n) in e.lock.nodes.iter().enumerate() {
        require(
            n.id == format!("K{i:02}")
                && n.status
                    == if i == 14 {
                        "BLOCKED_TERMINAL"
                    } else {
                        "VERIFIED_SCOPED"
                    },
            "predecessor status",
        )?;
        require(
            n.attempts == 1
                && p.nodes[i].attempts_used == 1
                && p.nodes[i].status == n.status
                && p.nodes[i].evidence.as_deref() == Some(n.path.as_str()),
            "predecessor plan evidence",
        )?;
        require(
            e.index.get(&n.path).is_some_and(|x| x.sha256 == n.sha256),
            "predecessor receipt pin",
        )?;
        let r = e.read(&n.path)?;
        require(
            r["status"] == n.status
                && r["release_accepted"] == false
                && r["original_v03"] == "BLOCKED_UNCHANGED",
            "predecessor receipt scope",
        )?;
        rows.push(r);
    }
    e.receipts = rows;
    Ok(e)
}
/// The independent benchmark compares two representations of the same verified byte set.
pub fn verify(root: &Path, memory: bool) -> Result<Value> {
    let e = load_evidence(root, memory)?;
    Ok(
        json!({"schema":"metroflow_akm3_k15_evidence_verify_v1","status":"VERIFIED_PINNED_EVIDENCE","lock_sha256":LOCK_SHA,"predecessors":e.lock.nodes,"files":e.index.len(),"bytes":e.bytes,"release_accepted":false,"original_v03":"BLOCKED_UNCHANGED"}),
    )
}
#[cfg(test)]
mod pin_tests {
    use super::*;
    #[test]
    fn rejects_wrong_bytes_and_parent_traversal() {
        let dir =
            std::env::temp_dir().join(format!("metroflow-k15-pin-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        fs::write(dir.join("test"), b"hello").unwrap();
        let mut pin = Pin {
            path: "test".into(),
            sha256: crate::sha(b"hello"),
            bytes: 5,
            origin: "fixture".into(),
        };
        assert!(pin_bytes(&dir, &pin, false).is_ok());
        assert!(pin_bytes(&dir, &pin, true).is_ok());
        fs::write(dir.join("test"), b"world").unwrap();
        assert!(pin_bytes(&dir, &pin, false).is_err());
        pin.path = "../test".into();
        assert!(pin_bytes(&dir, &pin, false).is_err());
        fs::remove_file(dir.join("test")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
