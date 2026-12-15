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

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufReader, Read},
    path::{Path, PathBuf},
};
pub const PLAN_SHA: &str = "80f64cb836782f1557f70eece21a1431e7e9f5aefdc0c208758ccef30b143313";
pub const MATRIX_SHA: &str = "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a";
const K11: &str = "artifacts/akm3_k11_original_preflight_20261130/manifests";
const K12: &str = "artifacts/akm3_k12_valley_full_day_20261130";
const K13: &str = "artifacts/akm3_k13_heldout_cities_20261130";
const HIST: &str = "artifacts/v03_adaptive_rank_20261128";
#[allow(dead_code)]
const K14: &str = "artifacts/akm3_k14_product_contract_20261130";
const Q: u64 = 16_000_000_000;
const MANIFESTS: [&str; 3] = [
    crate::service_feasibility::RIVER_SHA,
    crate::service_feasibility::COASTAL_SHA,
    crate::service_feasibility::SOURCE_SHA,
];
const RESEARCH_RECEIPTS: [&str; 3] = [
    "36cd55608a3342d91e34d6ebae47cb4ceb4311a4055a5549a50b79690569ffae",
    "19f57b50d4e9b3d8ee77687c7a7ddbdbfb7740e9ec93adfd43af931f857d28be",
    "d28c8eb371920537f8f6ab32fb6761d8417ab9a41eae22e57c55c3f008097aee",
];
fn req(b: bool, s: &str) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub fn digest(p: &Path) -> Result<String> {
    let mut f = BufReader::new(fs::File::open(p).map_err(err)?);
    let mut h = Sha256::new();
    let mut b = [0; 65536];
    loop {
        let n = f.read(&mut b).map_err(err)?;
        if n == 0 {
            break;
        }
        h.update(&b[..n]);
    }
    Ok(format!("{:x}", h.finalize()))
}
fn read(p: &Path) -> Result<Value> {
    req(
        fs::metadata(p).map_err(err)?.len() <= 16 * 1024 * 1024,
        "review JSON size bound",
    )?;
    serde_json::from_reader(BufReader::new(fs::File::open(p).map_err(err)?)).map_err(err)
}
fn pinned(p: &Path, h: &str) -> Result<Value> {
    // Read and hash the same bounded byte stream (not a path-only claim).
    req(
        fs::metadata(p).map_err(err)?.len() <= 16 * 1024 * 1024,
        "pinned JSON size bound",
    )?;
    let b = fs::read(p).map_err(err)?;
    req(
        format!("{:x}", Sha256::digest(&b)) == h,
        &format!("pinned bytes differ: {}", p.display()),
    )?;
    serde_json::from_slice(&b).map_err(err)
}
fn uint(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("required u64".into())
}
fn text(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or("required string".into())
}
fn manifest_path(root: &Path, i: usize) -> PathBuf {
    root.join(K11).join(format!("{}.dt10.json", CASES[i]))
}
fn research_path(root: &Path, i: usize) -> PathBuf {
    if i == 2 {
        root.join(K12).join("runs/RECEIPT.json")
    } else {
        root.join(K13)
            .join("runs")
            .join(CASES[i])
            .join("RECEIPT.json")
    }
}
fn checked_sum(vals: impl IntoIterator<Item = u64>) -> Result<u64> {
    vals.into_iter()
        .try_fold(0u64, |a, b| a.checked_add(b).ok_or("mass overflow".into()))
}
fn weighted_ledger(r: &Value, persons: u64) -> Result<Value> {
    let l = &r["terminal_ledger"];
    let t = &l["person_total"];
    req(l["quanta_per_person"] == Q, "person lattice")?;
    let (d, s, u, c, a, p, f) = (
        uint(&t["source_q"])?,
        uint(&t["supported_q"])?,
        uint(&t["unsupported_q"])?,
        uint(&t["completed_q"])?,
        uint(&t["active_q"])?,
        uint(&t["pending_q"])?,
        uint(&t["unreleased_q"])?,
    );
    req(
        d == persons * Q && checked_sum([s, u])? == d && checked_sum([c, a, p, f])? == s,
        "weighted source partition",
    )?;
    for (name, n) in [
        ("car", persons * 3 / 5),
        ("bus", persons / 4),
        ("noncar", persons * 3 / 20),
    ] {
        let v = &l["person_by_mode"][name];
        let mass = uint(&v["source_q"])?;
        req(
            mass == n * Q
                && checked_sum([uint(&v["supported_q"])?, uint(&v["unsupported_q"])?])? == mass,
            "weighted mode partition",
        )?;
        req(
            uint(&v["supported_q"])?
                == checked_sum(
                    ["completed_q", "active_q", "pending_q", "unreleased_q"]
                        .into_iter()
                        .map(|k| uint(&v[k]))
                        .collect::<Result<Vec<_>>>()?,
                )?,
            "weighted mode residual",
        )?;
    }
    for k in [
        "source_q",
        "supported_q",
        "unsupported_q",
        "completed_q",
        "active_q",
        "pending_q",
        "unreleased_q",
    ] {
        req(
            uint(&t[k])?
                == checked_sum(
                    ["car", "bus", "noncar"]
                        .into_iter()
                        .map(|m| uint(&l["person_by_mode"][m][k]))
                        .collect::<Result<Vec<_>>>()?,
                )?,
            "weighted mode sum",
        )?;
    }
    let g = &l["cargo"];
    req(
        g["source_g"] == 1000000
            && checked_sum([uint(&g["supported_g"])?, uint(&g["unsupported_g"])?])? == 1000000,
        "weighted cargo source partition",
    )?;
    req(
        uint(&g["supported_g"])?
            == checked_sum(
                ["completed", "active", "pending", "unreleased"]
                    .into_iter()
                    .map(|k| uint(&g["mass_g"][k]))
                    .collect::<Result<Vec<_>>>()?,
            )?,
        "weighted cargo terminal partition",
    )?;
    let rank = &l["rank"];
    req(
        uint(&rank["dispatched"])?
            == checked_sum([
                uint(&rank["delivered"])?,
                uint(&rank["live"])?,
                uint(&rank["pending"])?,
            ])?,
        "weighted rank partition",
    )?;
    Ok(l.clone())
}
/// Audit pinned historical research outputs against the original case contract.
/// No generic positive release verdict is produced.
pub fn crosswalk(root: &Path) -> Result<Value> {
    let plan = pinned(&root.join("docs/v1/PLAN.json"), PLAN_SHA)?;
    let matrix = pinned(&root.join("scenarios/v1/release_matrix.json"), MATRIX_SHA)?;
    let node = plan["nodes"]
        .as_array()
        .ok_or("plan nodes")?
        .iter()
        .find(|v| v["id"] == "V03")
        .ok_or("V03 missing")?;
    req(
        plan["version"] == "1.1.55"
            && node["status"] == "BLOCKED"
            && plan["release_evidence"] == json!({}),
        "original authority",
    )?;
    req(
        matrix["population"] == 100000
            && matrix["horizon_s"] == DAY
            && matrix["repeat"] == 3
            && matrix["limits"]["wall_s"] == 7200
            && matrix["limits"]["peak_rss_bytes"] == RSS,
        "matrix bounds",
    )?;
    let cases = matrix["cases"].as_array().ok_or("matrix cases")?;
    req(
        cases.len() == 3 && cases.iter().zip(CASES).all(|(a, b)| a["id"] == b),
        "matrix case identity/order",
    )?;
    let d12 = pinned(
        &root.join(K12).join("C10_DISPOSITION.json"),
        "b801f820b318f99cdab3a86bcc3591954a860363ccc2991f0af660696e4c7a24",
    )?;
    let d13 = pinned(
        &root.join(K13).join("C10_DISPOSITION.json"),
        "98a0c7c1e5ba09f20712d1a1d7111aa29a8a30b5b3c5cb63dd19f05b0b0eacf0",
    )?;
    req(
        d12["research_full_days_passed"] == 1
            && d13["research_full_days_passed"] == 3
            && d13["new_research_full_days_passed"] == 2
            && d12["release_accepted"] == false
            && d13["release_accepted"] == false,
        "predecessor scope",
    )?;
    let mut rows = Vec::new();
    let mut facts = Vec::new();
    for i in 0..3 {
        let m = pinned(&manifest_path(root, i), MANIFESTS[i])?;
        let r = pinned(&research_path(root, i), RESEARCH_RECEIPTS[i])?;
        let f = &r["full"];
        let p = &f["plan"];
        let st = &m["static"];
        let cal = &m["calendar"];
        let original_runs = st["corridors"]
            .as_array()
            .ok_or("original corridor registry")?
            .len();
        req(
            m["schema"] == "metroflow_native_declaration_v1"
                && m["byte_budget"] == ACCOUNT
                && st["step_s"].as_f64() == Some(10.)
                && original_runs == 24,
            "original declaration",
        )?;
        let model = if i == 2 {
            "akm3-k11-valley-weighted-rank-v0"
        } else {
            "akm3-k13-source-weighted-rank-v0"
        };
        req(
            r["status"] == "VERIFIED_SCOPED_FULL_DAY"
                && r["model_identity"] == model
                && r["research_full_day_verified"] == true
                && r["checkpoint_bytes_equal"] == true
                && r["release_accepted"] == false
                && r["original_transport_ticks"] == 0
                && f["time_s"] == DAY
                && f["start_s"].as_f64() == Some(0.)
                && f["logical_steps"] == 691200,
            "weighted measured full day",
        )?;
        req(
            p["source_sha"] == MANIFESTS[i]
                && p["source_city"] == cal["city_identity"]
                && p["source_schedule"] == cal["schedule_identity"]
                && p["census"]["source_population"] == 100000
                && p["step"] == 4,
            "weighted source binding",
        )?;
        let l = weighted_ledger(&r, if i == 1 { 100000 } else { 120000 })?;
        let alt = uint(&p["census"]["alternative_bus_runs"])?;
        let empty = uint(&p["census"]["original_empty_bus_runs"])?;
        req(
            alt == [40, 0, 48][i] && empty == 24,
            "weighted registry binding",
        )?;
        let fact = DayEvidence {
            case: CASES[i].into(),
            repeat: 0,
            lineage: Lineage::WeightedResearch,
            source_bound: true,
            executable_bound: false,
            step_s: uint(&p["step"])? as f64 / 32.,
            start_s: 0,
            end_s: DAY,
            observed_ticks: uint(&f["logical_steps"])?,
            wall_s: r["full_elapsed_including_preparation_io_validation_s"]
                .as_f64()
                .ok_or("wall")?,
            peak_rss: uint(&f["peak_rss_bytes"])?,
            address_cap: uint(&f["address_space_limit_bytes"])?,
            accounting_cap: 0,
            executed: true,
            ledger_checked: true,
            independent_reload: true,
        };
        req(
            !eligible(&fact),
            "research cannot satisfy original day slot",
        )?;
        let native = format!(
            "native-whole-v1:{}:{}:bounded_bytes_v1:retained_capacity_v3",
            text(&st["identity"])?,
            ACCOUNT
        );
        rows.push(json!({"case":CASES[i],"source_sha":MANIFESTS[i],"original_native_identity":native,"research_receipt_sha":RESEARCH_RECEIPTS[i],"research_identity":model,"original_step_s":10,"research_step_s":fact.step_s,"original_bus_runs":original_runs,"research_original_empty_runs":empty,"research_alternative_runs":alt,"research_total_bus_runs":empty+alt,"same_source":true,"same_original_model":false,"original_credit":0,"research_terminal_ledger":l,"research_full_wall_s":fact.wall_s,"research_peak_rss_bytes":fact.peak_rss}));
        facts.push(fact);
    }
    Ok(
        json!({"schema":"metroflow_akm3_k14_crosswalk_v1","status":"DISTINCT_RESEARCH_NOT_PRODUCT","original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"plan_sha256":PLAN_SHA,"matrix_sha256":MATRIX_SHA,"required_full_days":9,"required_refinements":3,"research_full_days":3,"original_full_day_credit_from_research":count_days(&facts)?,"cases":rows,"research_facts":facts}),
    )
}
#[cfg(test)]
mod crosswalk_tests {
    use super::*;
    #[test]
    fn actual_frozen_crosswalk_not_product() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let r = crosswalk(&root).unwrap();
        assert_eq!(r["original_full_day_credit_from_research"], 0);
        assert_eq!(r["cases"][0]["research_total_bus_runs"], 64);
        assert_eq!(r["cases"][1]["research_total_bus_runs"], 24);
        assert_eq!(r["cases"][2]["research_total_bus_runs"], 72);
        assert_eq!(r["cases"][1]["research_step_s"], 0.125);
        assert_eq!(r["research_full_days"], 3);
    }
}

fn native_ledger(v: &Value) -> Result<()> {
    for name in ["persons", "vehicles", "cargo_kg"] {
        let l = &v["ledger"][name];
        let a = ["requested", "released", "completed", "pending", "active"]
            .map(|k| l[k].as_f64().unwrap_or(f64::NAN));
        req(a.iter().all(|x| x.is_finite()), "native ledger finite")?;
        let t = 1e-9 * a[0].abs().max(a[1].abs()).max(a[2].abs()).max(1.);
        req(
            a.iter().all(|x| *x >= -t)
                && (a[0] - a[1] - a[3]).abs() <= t
                && (a[1] - a[2] - a[4]).abs() <= t,
            "native ledger conservation",
        )?;
    }
    Ok(())
}
fn native_resources(v: &Value) -> Result<()> {
    req(
        uint(&v["byte_budget"])? == ACCOUNT
            && uint(&v["address_space_limit_bytes"])? <= RSS
            && uint(&v["address_space_limit_bytes"])? > 0
            && uint(&v["peak_rss_bytes"])? <= RSS
            && uint(&v["peak_rss_bytes"])? > 0,
        "native resources",
    )?;
    req(
        v["wall_s"]
            .as_f64()
            .is_some_and(|x| x.is_finite() && x > 0. && x <= 7200.),
        "native wall",
    )?;
    req(v["python_runtime_dependency"] == "none", "native runtime")?;
    native_ledger(v)
}
fn identity(m: &Value) -> Result<String> {
    req(
        m["byte_budget"] == ACCOUNT && m["schema"] == "metroflow_native_declaration_v1",
        "native manifest schema",
    )?;
    Ok(format!(
        "native-whole-v1:{}:{}:bounded_bytes_v1:retained_capacity_v3",
        text(&m["static"]["identity"])?,
        ACCOUNT
    ))
}
fn native_binding(v: &Value, m: &Value, h: &str, bin: &str) -> Result<()> {
    req(
        (v["schema"] == "metroflow_native_rust_host_v1"
            || v["schema"] == "metroflow_native_recovery_v1")
            && v["manifest_sha256"] == h
            && v["native_identity"] == identity(m)?
            && v["city_identity"] == m["calendar"]["city_identity"]
            && v["schedule_identity"] == m["calendar"]["schedule_identity"]
            && v["executable_sha256"] == bin,
        "native declaration / executable binding",
    )?;
    native_resources(v)
}
const STATE_KEYS: &[&str] = &[
    "native_identity",
    "city_identity",
    "schedule_identity",
    "calendar_legs",
    "calendar_totals",
    "time_s",
    "ledger",
    "road_totals",
    "road_class_ledgers",
    "byte_budget",
    "canonical_logical_sha256",
    "canonical_logical_bytes",
    "checkpoint_sha256",
    "checkpoint_bytes",
];
fn same_state(a: &Value, b: &Value) -> bool {
    STATE_KEYS.iter().all(|k| {
        a.get(k)
            .is_some_and(|v| !v.is_null() && b.get(k) == Some(v))
    })
}
/// Checkpoint may be a raw file or a lossless zstd representation; hash
/// uncompressed stream, not merely the compressed archive. Bound decode.
fn checkpoint_identity(p: &Path) -> Result<(String, u64)> {
    let mut r: Box<dyn Read> = if p.is_file() {
        Box::new(BufReader::new(fs::File::open(p).map_err(err)?))
    } else {
        let z = PathBuf::from(format!("{}.zst", p.display()));
        let mut d =
            zstd::stream::read::Decoder::new(fs::File::open(z).map_err(err)?).map_err(err)?;
        d.window_log_max(27).map_err(err)?;
        Box::new(d)
    };
    let mut h = Sha256::new();
    let mut n = 0u64;
    let mut b = [0u8; 65536];
    loop {
        let z = r.read(&mut b).map_err(err)?;
        if z == 0 {
            break;
        }
        n = n
            .checked_add(z as u64)
            .ok_or("checkpoint length overflow")?;
        req(n <= RSS, "checkpoint decode cap")?;
        h.update(&b[..z]);
    }
    req(n > 0, "empty checkpoint")?;
    Ok((format!("{:x}", h.finalize()), n))
}
fn check_checkpoint(p: &Path, v: &Value) -> Result<()> {
    let (h, n) = checkpoint_identity(p)?;
    req(
        v["checkpoint_sha256"] == h && v["checkpoint_bytes"] == n,
        "actual checkpoint byte identity",
    )
}
fn frontier_core(
    prior: &Value,
    rec: &Value,
    run: &Value,
    reload: &Value,
    m: &Value,
    bin: &str,
    exit: i32,
) -> Result<Value> {
    for v in [rec, run, reload] {
        native_binding(v, m, MANIFESTS[2], bin)?;
        req(v["threads"] == 1, "frontier fixed threads")?;
    }
    req(
        rec["status"] == "RECOVERED_CHECKPOINT_ONLY"
            && rec["time_s"].as_f64() == Some(25750.)
            && same_state(prior, rec),
        "historical exact frontier recovery",
    )?;
    req(
        run["start_s"].as_f64() == Some(25750.)
            && reload["status"] == "RECOVERED_CHECKPOINT_ONLY"
            && same_state(run, reload),
        "frontier independent recovery",
    )?;
    let ticks = run["tick_times_s"].as_array().ok_or("frontier tick list")?;
    let blocked = run["status"] == "BLOCKED";
    if blocked {
        req(
            exit == 2
                && run["time_s"].as_f64() == Some(25750.)
                && ticks.is_empty()
                && same_state(rec, run)
                && run["failure"]["kind"].is_string()
                && run["failure"]["message"].is_string(),
            "failed transaction must retain exact original state",
        )?;
    } else {
        req(
            exit == 0
                && run["status"] == "EXECUTED_FOR_REVIEW"
                && run["time_s"].as_f64() == Some(25760.)
                && ticks.len() == 1
                && run["failure"].is_null(),
            "successful frontier tick scope",
        )?;
    }
    Ok(
        json!({"status":if blocked{"BLOCKED_LOCAL_FRONTIER_VERIFIED"}else{"ONE_ORIGINAL_TICK_VERIFIED"},"case":CASES[2],"source_sha":MANIFESTS[2],"original_start_s":25750,"requested_end_s":25760,"observed_end_s":run["time_s"],"new_original_transport_ticks":ticks.len(),"exit_code":exit,"failure":run["failure"],"initial_state_exact":true,"rollback_exact":blocked,"independent_final_recovery":true,"run":run,"recovery":reload,"original_full_day_credit":0,"scope":"one original aligned transaction from authenticated prior state; no full-day or 8h acceptance"}),
    )
}
/// Verify the existing native campaign's *prefix* rows; never credit them.
/// Path construction uses the registered matrix IDs and fixed names only.
fn prefix_core(root: &Path, dir: &Path, prep_bin: &str, run_bin: &str) -> Result<Value> {
    let r = read(&dir.join("RECEIPT.json"))?;
    req(
        r["schema"] == "metroflow_v03_rust_campaign_v1"
            && r["mode"] == "PREFIX_PAIR_ONLY"
            && r["matrix_sha256"] == MATRIX_SHA
            && r["prepare_binary_sha256"] == prep_bin
            && r["run_binary_sha256"] == run_bin
            && r["threads"] == 1
            && r["required_full_runs"] == 9
            && r["completed_full_runs"] == 0,
        "prefix campaign binding",
    )?;
    req(
        r["status"] == "PREFIX_ONLY_NOT_ACCEPTANCE",
        "prefix campaign incomplete",
    )?;
    let mut facts = Vec::new();
    let mut rows = Vec::new();
    let c = r["cases"].as_array().ok_or("campaign cases")?;
    req(
        c.len() == 3 && c.iter().zip(CASES).all(|(x, y)| x["case"] == y),
        "prefix case census",
    )?;
    for (i, x) in c.iter().enumerate() {
        let folder = dir.join(CASES[i]);
        let m0 = pinned(&manifest_path(root, i), MANIFESTS[i])?;
        req(
            x["status"] == "PREFIX_EXECUTED"
                && x["prefix_pair"]["both_verified"] == true
                && x["refinement_status"] == "NOT_RUN_OR_INCOMPLETE"
                && x["checkpoint_replay"] == "NOT_FULL_DAY_TEST",
            "prefix scope",
        )?;
        let rs = x["runs"].as_array().ok_or("prefix rows")?;
        req(rs.len() == 2, "two actual prefixes")?;
        for (j, step) in [10, 5].into_iter().enumerate() {
            let mp = folder.join(format!("step{step}.manifest.json"));
            let hash = digest(&mp)?;
            let m = read(&mp)?;
            if j == 0 {
                req(hash == MANIFESTS[i], "fresh original coarse manifest bytes")?;
            } else {
                let mut st = m["static"].clone();
                st["step_s"] = m0["static"]["step_s"].clone();
                st["identity"] = m0["static"]["identity"].clone();
                req(
                    m["calendar"] == m0["calendar"]
                        && m["byte_budget"] == m0["byte_budget"]
                        && st == m0["static"],
                    "fine manifest differs beyond step identity",
                )?;
            }
            req(
                m["static"]["step_s"].as_f64() == Some(step as f64),
                "original prefix step",
            )?;
            let v = &rs[j];
            native_binding(v, &m, &hash, run_bin)?;
            req(
                v["status"] == "EXECUTED_FOR_REVIEW"
                    && v["validated"] == true
                    && v["start_s"].as_f64() == Some(0.)
                    && v["time_s"].as_f64() == Some(20.)
                    && v["step_s"].as_f64() == Some(step as f64)
                    && v["resume_verified"] == true
                    && v["recovery"]["matches_successful_run"] == true
                    && v["timeout"] == false,
                "actual original prefix row",
            )?;
            req(
                v["total_wall_s"]
                    .as_f64()
                    .is_some_and(|z| z > 0. && z <= 7200.),
                "prefix combined wall",
            )?;
            let ticks = v["tick_times_s"].as_array().ok_or("prefix tick times")?;
            req(
                ticks.len() == 20 / step
                    && ticks
                        .iter()
                        .all(|z| z.as_f64().is_some_and(|x| x.is_finite() && x >= 0.)),
                "prefix tick census",
            )?;
            let stem = folder.join(format!("dt{step}-r0"));
            let rec = read(&stem.with_extension("recovery.json"))?;
            native_binding(&rec, &m, &hash, run_bin)?;
            req(
                rec["status"] == "RECOVERED_CHECKPOINT_ONLY" && same_state(v, &rec),
                "prefix independent state",
            )?;
            check_checkpoint(&stem.with_extension("bin"), v)?;
            if j == 0 {
                facts.push(DayEvidence {
                    case: CASES[i].into(),
                    repeat: 0,
                    lineage: Lineage::OriginalNative,
                    source_bound: true,
                    executable_bound: true,
                    step_s: 10.,
                    start_s: 0,
                    end_s: 20,
                    observed_ticks: ticks.len() as u64,
                    wall_s: v["total_wall_s"].as_f64().unwrap(),
                    peak_rss: uint(&v["peak_rss_bytes"])?,
                    address_cap: uint(&v["address_space_limit_bytes"])?,
                    accounting_cap: ACCOUNT,
                    executed: true,
                    ledger_checked: true,
                    independent_reload: true,
                });
            }
            rows.push(json!({"case":CASES[i],"step_s":step,"time_s":20,"manifest_sha256":hash,"checkpoint_sha256":v["checkpoint_sha256"],"canonical_logical_sha256":v["canonical_logical_sha256"],"tick_count":ticks.len(),"wall_s":v["total_wall_s"],"peak_rss_bytes":v["peak_rss_bytes"],"ledger":v["ledger"],"independent_reload":true,"original_full_day_credit":0,"original_refinement_credit":0}));
        }
    }
    Ok(
        json!({"status":"VERIFIED_ORIGINAL_SHORT_PREFIX_ONLY","rows":rows,"facts":facts,"original_full_days":count_days(&facts)?,"original_8h_refinements":0,"scope":"actual 20-second paired prefixes before first service, not 8h refinement"}),
    )
}
#[cfg(test)]
mod validation_tests {
    use super::*;
    #[test]
    fn native_ledger_and_replay_fail_closed() {
        let l = json!({"requested":10.,"released":7.,"completed":3.,"pending":3.,"active":4.});
        let mut v = json!({"ledger":{"persons":l,"vehicles":l,"cargo_kg":l}});
        assert!(native_ledger(&v).is_ok());
        v["ledger"]["persons"]["pending"] = json!(2.);
        assert!(native_ledger(&v).is_err());
        v["ledger"]["persons"]["pending"] = Value::Null;
        assert!(native_ledger(&v).is_err());
        assert!(!same_state(&json!({}), &json!({})));
        let mut a = json!({});
        for &k in STATE_KEYS {
            a[k] = json!("bound");
        }
        assert!(same_state(&a, &a));
        let mut b = a.clone();
        b["canonical_logical_sha256"] = json!("different");
        assert!(!same_state(&a, &b));
    }
}

/// This K14 review is frozen to the original evidence and one actual frontier
/// transaction. It cannot grant release acceptance, including in case of
/// unexpected local progress.
pub fn review(root: &Path, runs: &Path, prior_checkpoint: &Path, binaries: &Path) -> Result<Value> {
    let c = crosswalk(root)?;
    let prep_bin = digest(&binaries.join("metroflow-frozen-prepare"))?;
    let run_bin = digest(&binaries.join("metroflow-native-run"))?;
    let campaign_bin = digest(&binaries.join("metroflow-v03-campaign"))?;
    let prefix = prefix_core(root, &runs.join("prefix"), &prep_bin, &run_bin)?;
    let prior = pinned(
        &root.join(HIST).join("S09_digest_v4.json"),
        "621be9ffc43de72854d0a0021df5bddbe519765eaf4dbb2d3bcc7a43c80393c0",
    )?;
    let m = pinned(&manifest_path(root, 2), MANIFESTS[2])?;
    let frontier = runs.join("frontier");
    let rec = read(&frontier.join("initial.recovery.json"))?;
    let run = read(&frontier.join("result.json"))?;
    let reload = read(&frontier.join("result.recovery.json"))?;
    let exit = fs::read_to_string(frontier.join("result.exit"))
        .map_err(err)?
        .trim()
        .parse::<i32>()
        .map_err(err)?;
    check_checkpoint(prior_checkpoint, &prior)?;
    let fr = frontier_core(&prior, &rec, &run, &reload, &m, &run_bin, exit)?;
    let result = frontier.join("result.bin");
    if result.exists() || PathBuf::from(format!("{}.zst", result.display())).exists() {
        check_checkpoint(&result, &run)?;
    } else {
        // A retained original identical checkpoint is the exact representation,
        // only when the verified transaction rolled back.
        req(
            fr["rollback_exact"] == true && same_state(&run, &prior),
            "missing unique frontier checkpoint",
        )?;
    }
    let before = fs::read_to_string(frontier.join("source.before.sha256")).map_err(err)?;
    let after = fs::read_to_string(frontier.join("source.after.sha256")).map_err(err)?;
    req(
        before.trim() == text(&prior["checkpoint_sha256"])? && after == before,
        "immutable frontier input",
    )?;
    req(
        digest(&binaries.join("metroflow-native-run"))? == run_bin
            && digest(&binaries.join("metroflow-frozen-prepare"))? == prep_bin
            && digest(&binaries.join("metroflow-v03-campaign"))? == campaign_bin,
        "native executable changed during review",
    )?;
    let historical = pinned(
        &root.join(HIST).join("S09_junction_blocker.json"),
        "9c83351743f538d307f14d4f960c55788a8039edbf0a57a7d3501cefc07cf14d",
    )?;
    let slots=CASES.iter().flat_map(|case|(0..3).map(move |repeat|json!({"case":case,"repeat":repeat,"status":"NOT_ATTEMPTED_IN_K14","credit":0}))).collect::<Vec<_>>();
    let refs=CASES.iter().map(|case|json!({"case":case,"step_pair_s":[10,5],"horizon_s":28800,"status":"NOT_ATTEMPTED_IN_K14","credit":0})).collect::<Vec<_>>();
    Ok(
        json!({"schema":"metroflow_akm3_k14_review_v1","node":"K14","status":"BLOCKED_TERMINAL","decision":"ORIGINAL_CONTRACT_UNSATISFIED_NO_PRODUCT_PROMOTION","original_v03":"BLOCKED_UNCHANGED","release_accepted":false,"product_review_authorized":false,"plan_sha256":PLAN_SHA,"matrix_sha256":MATRIX_SHA,"research_full_days_passed":3,"original_full_days_passed":0,"original_full_days_required":9,"original_8h_refinements_passed":0,"original_8h_refinements_required":3,"original_full_day_attempts_this_loop":0,"original_new_transport_ticks":fr["new_original_transport_ticks"],"native_prefix_pairs":prefix,"original_frontier":fr,"historical_adaptive_blocker":historical,"original_slots":slots,"original_refinement_slots":refs,"crosswalk":c,"native_executable_sha256":{"prepare":prep_bin,"run":run_bin,"campaign":campaign_bin},"scope":"read-only product-contract evidence review; fixed research candidate is not original native, no repeat of unchanged blocked full matrix, no release authorization","next_node":"K15","automatic_next":false}),
    )
}
#[cfg(test)]
mod frontier_tests {
    use super::*;
    #[test]
    fn actual_historical_recovery_binds_original_manifest() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let r = read(&root.join(HIST).join("S09_digest_v4.json")).unwrap();
        let m = pinned(&manifest_path(&root, 2), MANIFESTS[2]).unwrap();
        native_binding(
            &r,
            &m,
            MANIFESTS[2],
            r["executable_sha256"].as_str().unwrap(),
        )
        .unwrap();
        let mut a = r.clone();
        a["native_identity"] = json!(format!(
            "{}:causal-adaptive-rank-v1:4:500",
            r["native_identity"].as_str().unwrap()
        ));
        assert!(native_binding(
            &a,
            &m,
            MANIFESTS[2],
            r["executable_sha256"].as_str().unwrap()
        )
        .is_err());
        a = r.clone();
        a["byte_budget"] = json!(ACCOUNT + 1);
        assert!(native_binding(
            &a,
            &m,
            MANIFESTS[2],
            r["executable_sha256"].as_str().unwrap()
        )
        .is_err());
    }
}
