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

fn rel(e: &Evidence, i: usize, name: &str) -> Result<Value> {
    let p = Path::new(&e.lock.nodes[i].path)
        .parent()
        .ok_or("receipt parent")?
        .join(name);
    e.read(p.to_str().ok_or("receipt path")?)
}
fn measure(l: &Ledger) -> Value {
    json!({"source_q":l.source_q,"supported_q":l.supported_q,"unsupported_q":l.unsupported_q,"completed_q":l.completed_q,"active_q":l.active_q,"pending_q":l.pending_q,"unreleased_q":l.unreleased_q,"completed_chain_q":l.completed_chain_q,"source_completion_fraction":ratio(l.completed_q,l.source_q),"conditional_completion_fraction":ratio(l.completed_q,l.supported_q),"support_fraction":ratio(l.supported_q,l.source_q)})
}
fn sum_days(d: &[Day]) -> Result<Value> {
    require(
        unique_days(&d.iter().map(|x| x.key.clone()).collect::<Vec<_>>())? == 3,
        "distinct full-day cases",
    )?;
    let mut total = Ledger::default();
    let mut modes = BTreeMap::new();
    let mut cargo = Cargo {
        source_g: 0,
        supported_g: 0,
        unsupported_g: 0,
        completed_g: 0,
        active_g: 0,
        pending_g: 0,
        unreleased_g: 0,
    };
    let (mut logical, mut executed, mut skipped, mut runs, mut cohorts) = (0, 0, 0, 0, 0);
    for k in MODES {
        let m = d.iter().try_fold(Ledger::default(), |a, x| {
            a.merge(x.modes.get(k).ok_or("missing mode")?)
        })?;
        total = total.merge(&m)?;
        modes.insert(k, measure(&m));
    }
    for x in d {
        cargo = cargo.merge(&x.cargo)?;
        logical = add(logical, x.logical_steps)?;
        executed = add(executed, x.executed_steps)?;
        skipped = add(skipped, x.skipped_steps)?;
        runs = add(runs, x.runs)?;
        cohorts = add(cohorts, x.cohorts)?;
    }
    require(
        d.iter()
            .try_fold(Ledger::default(), |a, x| a.merge(&x.total))?
            == total
            && add(executed, skipped)? == logical,
        "pooled accounting",
    )?;
    require(
        total.source_q == 340000 * Q
            && total.completed_q == total.supported_q
            && total.source_q - total.completed_q == total.unsupported_q,
        "pooled support bound",
    )?;
    let unsupported_bus = u(&modes["bus"]["unsupported_q"])?;
    let unsupported_noncar = u(&modes["noncar"]["unsupported_q"])?;
    Ok(
        json!({"scope":"sum over three distinct synthetic scenario-days, not a single city or sample population inference","quanta_per_person":Q,"unique_research_days":d.len(),"total":measure(&total),"mode_totals":modes,"cargo":cargo,"minimum_additional_support_q_for_full_source":total.unsupported_q,"bus_noncar_share_of_unsupported":ratio(add(unsupported_bus,unsupported_noncar)?,total.unsupported_q),"logical_steps":logical,"executed_steps":executed,"skipped_steps":skipped,"carrier_runs_across_scenarios":runs,"owner_cohorts_across_scenarios":cohorts}),
    )
}
fn original(e: &Evidence) -> Result<Value> {
    let k11 = &e.receipts[11];
    let k14 = &e.receipts[14];
    let pre = &k11["original_native_prefix"];
    let r = rel(e, 11, "runs/original.json")?;
    let rr = rel(e, 11, "runs/original.recovery.json")?;
    require(
        k11["original_native_prefix_ticks"] == 12
            && pre["start_s"] == 25320
            && pre["end_s"] == 25440
            && pre["step_s"] == 10
            && pre["recovery_exact"] == true
            && r["status"] == "EXECUTED_FOR_REVIEW"
            && r["start_s"].as_f64() == Some(25320.)
            && r["time_s"].as_f64() == Some(25440.)
            && r["tick_times_s"].as_array().is_some_and(|a| a.len() == 12)
            && rr["status"] == "RECOVERED_CHECKPOINT_ONLY"
            && rr["canonical_logical_sha256"] == r["canonical_logical_sha256"]
            && rr["checkpoint_sha256"] == r["checkpoint_sha256"],
        "original active prefix evidence",
    )?;
    let frontier = &k14["original_frontier"];
    let limit = u(&frontier["logical_record_limit"])?;
    let rejected = u(&frontier["rejected_logical_rows"])?;
    require(
        k14["status"] == "BLOCKED_TERMINAL"
            && k14["original_transport_ticks"] == 0
            && k14["original_short_initial_ticks"] == 18
            && frontier["start_s"] == 25750
            && frontier["target_s"] == 25760
            && f(&frontier["retained_s"])? == 25750.
            && frontier["rollback_exact"] == true
            && frontier["failure"]["kind"] == "Resource"
            && frontier["failure"]["message"] == "packet state budget"
            && rejected > limit
            && rejected - limit == u(&frontier["excess_rows"])?,
        "original bounded obstruction",
    )?;
    let slots = k14["original_slots"].as_array().ok_or("original slots")?;
    let refs = k14["original_refinement_slots"]
        .as_array()
        .ok_or("original refinement slots")?;
    let keys: BTreeSet<_> = slots
        .iter()
        .map(|x| Ok((s(&x["case"])?, u(&x["repeat"])?)))
        .collect::<Result<_>>()?;
    require(
        slots.len() == 9
            && keys.len() == 9
            && CASES
                .iter()
                .all(|c| (0..3).all(|i| keys.contains(&(*c, i))))
            && slots
                .iter()
                .all(|x| x["credit"] == 0 && x["status"] == "NOT_ATTEMPTED_IN_K14"),
        "original slots remain uncredited",
    )?;
    require(
        refs.len() == 3
            && CASES.iter().all(|c| {
                refs.iter()
                    .filter(|r| {
                        r["case"] == *c && r["credit"] == 0 && r["status"] == "NOT_ATTEMPTED_IN_K14"
                    })
                    .count()
                    == 1
            }),
        "original refinement slots remain uncredited",
    )?;
    for i in 11..15 {
        require(
            e.receipts[i]["original_full_days_passed"] == 0
                && e.receipts[i]["original_8h_refinements_passed"] == 0,
            "original no acceptance",
        )?;
    }
    let k13 = &e.receipts[13];
    require(
        e.receipts[12]["research_full_days_passed"] == 1
            && k13["new_research_full_days_passed"] == 2
            && k13["research_full_days_passed"] == 3
            && k14["research_full_days_passed"] == 3,
        "historical cumulative count",
    )?;
    Ok(
        json!({"status":"BLOCKED_UNCHANGED","full_days":0,"required_full_days":9,"refinements":0,"required_refinements":3,"original_native_active_prefix_ticks":12,"original_native_preservice_ticks":18,"new_frontier_ticks":0,"original_active_prefix":pre,"frontier":frontier,"historical_adaptive_failure":e.read("artifacts/v03_adaptive_rank_20261128/S09_junction_blocker.json")?,"release_accepted":false}),
    )
}
fn claim_map(e: &Evidence) -> Result<Value> {
    let k1 = rel(e, 1, "C07_summary.json")?;
    let k2 = &e.receipts[2];
    let k3 = &e.receipts[3];
    let k4 = rel(e, 4, "C07_summary.json")?;
    let k5 = &e.receipts[5];
    let k6 = &e.receipts[6];
    let k7 = &e.receipts[7];
    let k8 = &e.receipts[8];
    let k9 = &e.receipts[9];
    let k10 = &e.receipts[10];
    require(
        k2["ring_gate"] == true
            && k2["all_fine_network_drained"] == false
            && k2["candidate_selected"] == false
            && k3["local_gate"] == true
            && k3["all_fine_network_drained"] == false
            && k3["candidate_selected"] == false,
        "negative kinetic witnesses retained",
    )?;
    require(
        k4["spatial_exact"] == true
            && k4["finite_volume_gate"] == true
            && k4["fine_drained"] == true
            && k6["original_full_bus_activity_chain_ceiling_q"] == 0,
        "scoped supply and original service negative",
    )?;
    let pairs = k8["pairs"].as_array().ok_or("K08 pairs")?;
    let value = |name: &str| -> Result<u64> {
        u(&pairs
            .iter()
            .find(|a| a["name"] == name)
            .ok_or("K08 pair name")?["epoch"]["total_outward_elapsed_ticks"])
    };
    let fixed = value("BypassFixed")?;
    let wide = value("BypassWide")?;
    let stale = value("StaleFixed")?;
    let stalewide = value("StaleWide")?;
    require(
        wide < fixed && stalewide > stale && value("BypassNarrow")? == fixed,
        "information effects opposite signs",
    )?;
    let growth = k8["growth"].as_array().ok_or("K08 growth")?;
    let grow = |name: &str| -> Result<u64> {
        u(&growth
            .iter()
            .find(|a| a["name"] == name)
            .ok_or("K08 growth name")?["cumulative_completed_legs"])
    };
    let a = grow("AddRemove")?;
    let b = grow("NoBypassControl")?;
    require(a == 44 && b == 36, "lagged demand witness")?;
    let mut scale = Vec::new();
    for arm in k9["arms"]
        .as_array()
        .ok_or("K09 arms")?
        .iter()
        .filter(|a| a["config"]["population"] == 100000)
    {
        let v = arm["snapshots"]
            .as_array()
            .and_then(|x| x.last())
            .ok_or("K09 terminal snapshot")?;
        let mut requested = 0;
        let mut completed = 0;
        for mode in ["Car", "Bus", "Walk"] {
            requested = add(requested, u(&v["modes"][mode]["requested_legs"])?)?;
            completed = add(completed, u(&v["modes"][mode]["completed_legs"])?)?;
        }
        require(
            requested == 120000 && completed <= requested && v["absolute_seconds"] == 72000,
            "authored scale census",
        )?;
        scale.push(json!({"stress":arm["config"]["stress"],"population":100000,"horizon_start_s":21600,"horizon_end_s":72000,"requested":requested,"completed":completed,"residual":requested-completed,"active_runs":v["active_runs"],"bridges":v["bridges"]}));
    }
    require(
        scale.len() == 2 && scale[0]["completed"] == 120000 && scale[1]["completed"] == 113885,
        "K09 negative stress",
    )?;
    require(
        k10["selection"]["selected"] == "combined"
            && k10["selection"]["threads"] == 1
            && k10["main_trials"] == 60
            && k10["confirmation_trials"] == 9
            && k10["allocation_trials"] == 2,
        "measured cost selection",
    )?;
    let sel = &k10["selection"];
    let mut cost = Vec::new();
    for key in ["False", "True"] {
        let x = &sel["main"][key];
        let b = &x["baseline"];
        let c = &x["combined"];
        cost.push(json!({"stress":key=="True","baseline_window_s":b["window_median_s"],"combined_window_s":c["window_median_s"],"window_speedup":f(&b["window_median_s"])?/f(&c["window_median_s"])?,"baseline_total_s":b["total_median_s"],"combined_total_s":c["total_median_s"],"total_speedup":f(&b["total_median_s"])?/f(&c["total_median_s"])?}));
    }
    let alloc = k10["allocation"]
        .as_array()
        .ok_or("K10 allocation trials")?;
    require(
        alloc.len() == 2
            && alloc[0]["same_physics"] == true
            && alloc[1]["same_physics"] == true
            && alloc[0]["economy"]["hot_loop_alloc_realloc_requested_bytes"]
                == alloc[1]["economy"]["hot_loop_alloc_realloc_requested_bytes"],
        "hot loop negative retained",
    )?;
    Ok(json!({
      "questions":[
        {"id":"Q1","status":"PARTIAL_LOCAL_POSITIVE_NETWORK_NEGATIVE","nodes":["K01","K02","K03"],"evidence":{"ring_aggregates":k1["aggregates"],"coupled_ring_gate":true,"coupled_network_drained":false,"carry_local_gate":true,"carry_network_drained":false},"remaining":"general interacting kinetic generator and liveness; no network closure promotion"},
        {"id":"Q2","status":"SCOPED_FIRST_ORDER","nodes":["K04","K05","K06","K07"],"evidence":{"fv_runs":k4["fv_runs"],"network_runs":k4["network_runs"],"aligned_spatial_exact":true,"owner_arms":k5["registered_arms"],"owner_atom_transfers":k5["independent_atom_transfers"],"original_parent_aware_bus_ceiling_q":k6["original_parent_aware_fixed_ceiling_q"],"original_full_chain_ceiling_q":k6["original_full_bus_activity_chain_ceiling_q"],"carrier_atom_transfers":k7["independent_atom_transfers"]},"remaining":"general kinetic/rank bridge, heterogeneous moving junction and continuum convergence"},
        {"id":"Q3","status":"SCOPED_CAUSAL_PAIRED","nodes":["K08"],"evidence":{"recurring_fixed_s":fixed as f64/32.,"recurring_wide_s":wide as f64/32.,"stale_fixed_s":stale as f64/32.,"stale_wide_s":stalewide as f64/32.,"recurring_gain_fraction":ratio(fixed-wide,fixed),"stale_harm_fraction":ratio(stalewide-stale,stale)},"remaining":"dynamic routing at city scale, behavioral calibration and active topology edit"},
        {"id":"Q4","status":"SCOPED_LAGGED_LAB","nodes":["K08"],"evidence":{"add_remove_completed_legs":a,"control_completed_legs":b},"remaining":"city-scale feedback and policy checkpoint/restart"},
        {"id":"Q5","status":"THREE_RESEARCH_DAYS_PRODUCT_BLOCKED","nodes":["K09","K10","K11","K12","K13","K14"],"evidence":{"authored_100k_windows":scale},"remaining":"all-source support, dynamic LUTI at scale, full-day refinement, original native acceptance"}],
      "axioms":[
        {"id":"A1","status":"LOCAL_ONLY","nodes":["K03"],"limit":"continuous characteristic local; city rank transport is first order"},
        {"id":"A2","status":"SCOPED","nodes":["K05","K06","K07","K12","K13"],"limit":"cohort mass, not distinct individual population; unsupported modes remain"},
        {"id":"A3","status":"LAB_ONLY","nodes":["K08"],"limit":"finite causal completed passages in authored lab; fixed routes in full days"},
        {"id":"A4","status":"SCOPED_EXACT","nodes":["K01","K04","K05"],"limit":"positive cone and integer rank partitions in registered domains"},
        {"id":"A5","status":"PARTIAL_NEGATIVE","nodes":["K01","K02"],"limit":"pair-only nonclosure and open-network liveness defect"},
        {"id":"A6","status":"LAB_ONLY","nodes":["K03","K08"],"limit":"mechanical and behavioral separation; no calibrated value model"},
        {"id":"A7","status":"LAB_ONLY","nodes":["K08","K09"],"limit":"lagged small lab growth, not integrated with 100k full-day runs"}],
      "matched_economy":{"main_trials":60,"confirmation_trials":9,"allocation_trials":2,"selected":"combined_scalar_1","main":cost,"confirmation":sel["confirmation"],"baseline_requested_alloc_bytes":alloc[0]["allocation_total_alloc_realloc_requested_bytes"][2],"combined_requested_alloc_bytes":alloc[1]["allocation_total_alloc_realloc_requested_bytes"][2],"hot_loop_alloc_realloc_requested_bytes":alloc[0]["economy"]["hot_loop_alloc_realloc_requested_bytes"],"zero_heap_hot_loop":false,"scope":"same K09 authored 34-link workload; no original native speedup claim"},
      "refinement":{"Valley":e.receipts[11]["matched_refinement"],"River":e.receipts[13]["cases"]["river_weekday_s17"]["refinement"],"Coastal":e.receipts[13]["cases"]["coastal_weekend_s41"]["refinement"],"scope":"8h weighted research prefix only, not full-day convergence or original 10s/5s"}
    }))
}
/// Recompute terminal evidence from actual pinned receipts; no automatic new
/// experiment or product decision. Inventory is explicitly the frozen C01 snapshot.
pub fn synthesis(root: &Path) -> Result<Value> {
    let e = load_evidence(root, false)?;
    let d = days(&e)?;
    let p = sum_days(&d)?;
    let original = original(&e)?;
    let map = claim_map(&e)?;
    let inv = read_exact_json(&e.root, &format!("{DIR}/C01_inventory.json"), INV_SHA)?;
    let inv_groups = inv["groups"].as_array().ok_or("inventory groups")?;
    require(
        inv_groups.iter().any(|x| {
            x["role"] == "legacy_science_or_support_not_certified_ported" && x["files"] == 249
        }),
        "legacy migration not erased",
    )?;
    let rows=e.lock.nodes.iter().zip(&e.receipts).map(|(n,r)|json!({"id":n.id,"status":n.status,"receipt":n.path,"sha256":n.sha256,"scope":r["scope"],"selected":r.get("selected_identity").or_else(||r.get("selected")).cloned(),"decision":r["decision"]})).collect::<Vec<_>>();
    Ok(
        json!({"schema":"metroflow_akm3_k15_terminal_v1","node":"K15","status":"VERIFIED_SCOPED","epoch_terminal":true,"research_decision":"CLOSE_AKM3_SCOPED_POSITIVE_AND_NEGATIVE","original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"automatic_next":false,"next_node":null,"original_transport_ticks":0,"new_research_full_days_passed":0,"research_full_days_passed":3,"original_full_days_passed":0,"original_8h_refinements_passed":0,
      "lock_sha256":LOCK_SHA,"verified_evidence_files":e.index.len(),"verified_evidence_bytes":e.bytes,"predecessor_nodes":rows,"cases":d,"pooled":p,"original":original,"scientific_claims":map,
      "migration":{"inventory_snapshot_sha256":INV_SHA,"inventory_scope":"tracked C01 source snapshot, not function parity or port percentage","groups":inv_groups,"legacy_full_port":false,"active_backend":"Rust","frontend":"Python stdlib read-only","residual_consumer_families":["src/metroflow/v1 and native_cli legacy adapters","src/metroflow/city,terrain_city,map geometry","src/metroflow/active_suffix,traffic,flow,pure_traffic kinetic/reference","src/metroflow/demand,routing,learning,landuse,sim legacy behavior","tools/run_v1_acceptance.py and run_v1_local_acceptance.py historical acceptance","src/metroflow/benchmarks and metrics, legacy UI/viz"],"source_file_inventory":format!("{DIR}/C01_inventory.json")},
      "remaining_decisions":["Original exact lineage: differentiated order-preserving packet row reduction and measured same-physics recovery, no guard relaxation.","Separate product proposal for weighted rank: support gaps, scale causal routing/LUTI, active-window/full-day refinement, explicit model approval.","Scientific kinetic-to-rank bridge and network liveness: preserve K02/K03 negative witnesses."],"no_new_epoch":true,"scope":"finite evidence synthesis only, no new transport or independent full dynamics integration"}),
    )
}
