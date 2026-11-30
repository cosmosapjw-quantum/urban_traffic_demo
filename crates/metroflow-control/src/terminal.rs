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

const CASES: [&str; 3] = [
    "valley_weekday_s7",
    "river_weekday_s17",
    "coastal_weekend_s41",
];
const K11: &str = "artifacts/akm3_k11_original_preflight_20261130/manifests";
const K12: &str = "artifacts/akm3_k12_valley_full_day_20261130/runs/RECEIPT.json";
const K13: &str = "artifacts/akm3_k13_heldout_cities_20261130/runs";
const MODES: [&str; 3] = ["car", "bus", "noncar"];
const MASS_KEYS: [&str; 7] = [
    "source_q",
    "supported_q",
    "unsupported_q",
    "completed_q",
    "active_q",
    "pending_q",
    "unreleased_q",
];
const RSS: u64 = 8 * 1024u64.pow(3);
const AS: u64 = 6 * 1024u64.pow(3);
fn u(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("missing exact unsigned integer".into())
}
fn s(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|x| !x.is_empty())
        .ok_or("missing identity string".into())
}
fn f(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or("missing finite value".into())
}
fn ratio(n: u64, d: u64) -> Option<f64> {
    if d == 0 {
        None
    } else {
        Some(n as f64 / d as f64)
    }
}
fn total_matches(total: &Value, l: &Ledger) -> Result<()> {
    let v = serde_json::to_value(l).map_err(error)?;
    require(
        MASS_KEYS
            .iter()
            .all(|k| total.get(k).is_some_and(|x| v.get(k) == Some(x))),
        "total person ledger differs from mode sum",
    )
}
#[derive(Clone, Debug, PartialEq, Serialize)]
struct Cargo {
    source_g: u64,
    supported_g: u64,
    unsupported_g: u64,
    completed_g: u64,
    active_g: u64,
    pending_g: u64,
    unreleased_g: u64,
}
impl Cargo {
    fn check(&self) -> Result<()> {
        require(
            add(self.supported_g, self.unsupported_g)? == self.source_g
                && add(
                    add(self.completed_g, self.active_g)?,
                    add(self.pending_g, self.unreleased_g)?,
                )? == self.supported_g,
            "cargo partition",
        )
    }
    fn merge(&self, b: &Self) -> Result<Self> {
        let r = Self {
            source_g: add(self.source_g, b.source_g)?,
            supported_g: add(self.supported_g, b.supported_g)?,
            unsupported_g: add(self.unsupported_g, b.unsupported_g)?,
            completed_g: add(self.completed_g, b.completed_g)?,
            active_g: add(self.active_g, b.active_g)?,
            pending_g: add(self.pending_g, b.pending_g)?,
            unreleased_g: add(self.unreleased_g, b.unreleased_g)?,
        };
        r.check()?;
        Ok(r)
    }
}
#[derive(Clone, Debug, Serialize)]
struct Day {
    case: String,
    key: DayKey,
    receipt_sha: String,
    checkpoint_sha: String,
    state_sha: String,
    source_population: u64,
    links: u64,
    links_used: u64,
    cohorts: u64,
    runs: u64,
    step_s: f64,
    logical_steps: u64,
    executed_steps: u64,
    skipped_steps: u64,
    wall_s: f64,
    peak_rss_bytes: u64,
    peak_as_bytes: u64,
    address_cap_bytes: u64,
    modes: BTreeMap<String, Ledger>,
    total: Ledger,
    cargo: Cargo,
    rank: Value,
    source_completion: Option<f64>,
    supported_completion: Option<f64>,
    original_credit: u64,
}
fn parse_day(case: &str, r: &Value, m: &Value, msha: &str, rsha: &str) -> Result<Day> {
    let i = CASES
        .iter()
        .position(|&x| x == case)
        .ok_or("unknown city")?;
    let model = if i == 0 {
        "akm3-k11-valley-weighted-rank-v0"
    } else {
        "akm3-k13-source-weighted-rank-v0"
    };
    let x = &r["full"];
    let p = &x["plan"];
    require(
        r["status"] == "VERIFIED_SCOPED_FULL_DAY"
            && r["model_identity"] == model
            && r["research_full_day_verified"] == true
            && r["checkpoint_bytes_equal"] == true
            && r["release_accepted"] == false
            && r["original_v03"] == "BLOCKED_UNCHANGED"
            && r["original_transport_ticks"] == 0
            && r["full_run_attempts"] == 1,
        "campaign scope",
    )?;
    require(
        x["status"] == "WEIGHTED_PREFIX_EXECUTED_SCOPED"
            && f(&x["start_s"])? == 0.
            && x["time_s"] == 86400
            && x["original_transport_ticks"] == 0
            && x["python_runtime_dependency"] == "none",
        "full day clock/runtime",
    )?;
    require(
        p["source_sha"] == msha
            && p["source_city"] == m["calendar"]["city_identity"]
            && p["source_schedule"] == m["calendar"]["schedule_identity"]
            && p["input_sha"] == r["input_sha256"]
            && p["census"]["source_population"] == 100000
            && p["step"] == 4
            && m["static"]["step_s"].as_f64() == Some(10.),
        "source and grid binding",
    )?;
    let key = DayKey {
        source_sha: msha.into(),
        city: s(&p["source_city"])?.into(),
        schedule: s(&p["source_schedule"])?.into(),
        input_sha: s(&p["input_sha"])?.into(),
        model: model.into(),
        horizon_s: 86400,
    };
    require(
        [&key.source_sha, &key.city, &key.schedule, &key.input_sha]
            .into_iter()
            .all(|x| valid_sha(x)),
        "source SHA format",
    )?;
    let (logical, executed, skipped) = (
        u(&x["logical_steps"])?,
        u(&x["executed_steps"])?,
        u(&x["skipped_steps"])?,
    );
    require(
        logical == 691200 && add(executed, skipped)? == logical,
        "step census",
    )?;
    let wall = f(&r["full_elapsed_including_preparation_io_validation_s"])?;
    let rss = u(&x["peak_rss_bytes"])?;
    let aspace = u(&x["peak_as_bytes"])?;
    let cap = u(&x["address_space_limit_bytes"])?;
    require(
        wall > 0.
            && wall <= 7200.
            && rss > 0
            && rss <= RSS
            && aspace > 0
            && aspace <= cap
            && cap == AS,
        "research measured resource scope",
    )?;
    let cp = s(&x["checkpoint_sha256"])?.to_owned();
    let phase = x["phases"]
        .as_array()
        .and_then(|a| a.last())
        .ok_or("missing final phase")?;
    let state = s(&phase["state_sha256"])?.to_owned();
    require(
        valid_sha(&cp)
            && valid_sha(&state)
            && f(&phase["time_s"])? == 86400.
            && r["replay"]["checkpoint_sha256"] == cp
            && r["replay"]["time_s"] == 86400
            && f(&r["replay"]["start_s"])? == 72000.,
        "suffix replay binding",
    )?;
    let l = &r["terminal_ledger"];
    for name in ["recover-full", "recover-replay"] {
        require(
            r[name]["status"] == "RECOVERED_FULL_DAY_RESEARCH_ONLY"
                && r[name]["terminal_ledger"] == *l
                && r[name]["checkpoint_sha256"] == cp,
            "independent terminal recovery",
        )?;
    }
    require(l["quanta_per_person"] == Q, "person lattice")?;
    let persons = if i == 2 { 100000 } else { 120000 };
    let mut total = Ledger::default();
    let mut modes = BTreeMap::new();
    for (name, d) in [
        ("car", persons * 3 / 5),
        ("bus", persons / 4),
        ("noncar", persons * 3 / 20),
    ] {
        let v: Ledger = serde_json::from_value(l["person_by_mode"][name].clone()).map_err(error)?;
        v.check()?;
        require(
            v.source_q == d * Q
                && v.completed_q == v.supported_q
                && v.completed_chain_q * 2 == v.completed_q,
            "mode source or support completion",
        )?;
        total = total.merge(&v)?;
        modes.insert(name.into(), v);
    }
    total_matches(&l["person_total"], &total)?;
    let g = &l["cargo"];
    let a = &g["mass_g"];
    let cargo = Cargo {
        source_g: u(&g["source_g"])?,
        supported_g: u(&g["supported_g"])?,
        unsupported_g: u(&g["unsupported_g"])?,
        completed_g: u(&a["completed"])?,
        active_g: u(&a["active"])?,
        pending_g: u(&a["pending"])?,
        unreleased_g: u(&a["unreleased"])?,
    };
    cargo.check()?;
    require(
        cargo.source_g == 1000000 && cargo.completed_g == cargo.supported_g,
        "cargo full support",
    )?;
    let rank = &l["rank"];
    let dispatched = u(&rank["dispatched"])?;
    let delivered = u(&rank["delivered"])?;
    require(
        dispatched == add(delivered, add(u(&rank["live"])?, u(&rank["pending"])?)?)?
            && rank["live"] == 0
            && rank["pending"] == 0
            && phase["rank"]["road_entered"] == phase["rank"]["road_exited"],
        "terminal rank residual",
    )?;
    let runs = u(&p["runs"])?;
    let links = u(&p["links"])?;
    let used = u(&phase["links_used"])?;
    require(
        phase["runs"]["done"] == runs && phase["runs"]["active"] == 0 && used > 0 && used <= links,
        "actual carrier and link census",
    )?;
    Ok(Day {
        case: case.into(),
        key,
        receipt_sha: rsha.into(),
        checkpoint_sha: cp,
        state_sha: state,
        source_population: 100000,
        links,
        links_used: used,
        cohorts: u(&p["person_cohorts"])?,
        runs,
        step_s: 0.125,
        logical_steps: logical,
        executed_steps: executed,
        skipped_steps: skipped,
        wall_s: wall,
        peak_rss_bytes: rss,
        peak_as_bytes: aspace,
        address_cap_bytes: cap,
        modes,
        total,
        cargo,
        rank: rank.clone(),
        source_completion: ratio(total.completed_q, total.source_q),
        supported_completion: ratio(total.completed_q, total.supported_q),
        original_credit: 0,
    })
}
fn days(e: &Evidence) -> Result<Vec<Day>> {
    let mut out = Vec::new();
    for (i, case) in CASES.iter().enumerate() {
        let rp = if i == 0 {
            K12.to_owned()
        } else {
            format!("{K13}/{case}/RECEIPT.json")
        };
        let mp = format!("{K11}/{case}.dt10.json");
        let d = parse_day(
            case,
            &e.read(&rp)?,
            &e.read(&mp)?,
            &e.index[&mp].sha256,
            &e.index[&rp].sha256,
        )?;
        out.push(d);
    }
    require(
        unique_days(&out.iter().map(|x| x.key.clone()).collect::<Vec<_>>())? == 3,
        "three distinct research sources",
    )?;
    Ok(out)
}
#[cfg(test)]
mod day_tests {
    use super::*;
    #[test]
    fn actual_valley_and_negative_clock_or_replay() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rp = root.join(K12);
        let mp = root.join(format!("{K11}/{}.dt10.json", CASES[0]));
        let r = crate::read_json(&rp).unwrap();
        let m = crate::read_json(&mp).unwrap();
        let h = crate::file_sha(&mp).unwrap();
        let rh = crate::file_sha(&rp).unwrap();
        let d = parse_day(CASES[0], &r, &m, &h, &rh).unwrap();
        assert_eq!(d.total.completed_q, 1145092858368000);
        assert_eq!(d.original_credit, 0);
        let mut a = r.clone();
        a["full"]["time_s"] = json!(72000);
        assert!(parse_day(CASES[0], &a, &m, &h, &rh).is_err());
        a = r.clone();
        a["recover-full"]["terminal_ledger"]["rank"]["live"] = json!(1);
        assert!(parse_day(CASES[0], &a, &m, &h, &rh).is_err());
        a = r;
        a["terminal_ledger"]["person_by_mode"]["bus"]["unsupported_q"] = json!(0);
        assert!(parse_day(CASES[0], &a, &m, &h, &rh).is_err());
    }
}
