//! Validate the six Q08 design documents and their immutable scientific inputs.
//! CLI prints the legacy human report. JSON modes also serve the thin frontend.
use metroflow_control::{file_sha, require, sha, Result};
use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{json, Map, Number, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt, fs,
    io::{self, Read},
    path::Path,
};

const PACKAGE: &str = "docs/qim/q08_readiness_design_20261209";
const MAX: usize = 64000;
const BANNED: [&str; 8] = [
    "delve",
    "crucial",
    "multifaceted",
    "nuanced",
    "landscape",
    "underscore",
    "leveraging",
    "facilitates",
];
const FILES: [&str; 6] = [
    "00_q07_baseline_readiness_report.json",
    "01_blocker_taxonomy_and_governance_gates.json",
    "02_track_t1_scientific_and_morphology_design.json",
    "03_track_t2_production_and_release_design.json",
    "04_execution_dag_tdd_and_verification_contract.json",
    "05_agent_handoff_protocol.json",
];
// Same strict recursive JSON semantics as the replay reader. Duplicate checking
// has to happen during deserialization, before keys can be overwritten.
struct Strict(Value);
struct StrictVisitor;
impl<'de> Visitor<'de> for StrictVisitor {
    type Value = Strict;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a JSON value with unique object keys")
    }
    fn visit_bool<E: de::Error>(self, x: bool) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::Bool(x)))
    }
    fn visit_i64<E: de::Error>(self, x: i64) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_u64<E: de::Error>(self, x: u64) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_f64<E: de::Error>(self, x: f64) -> std::result::Result<Strict, E> {
        Number::from_f64(x)
            .map(|n| Strict(Value::Number(n)))
            .ok_or_else(|| E::custom("nonfinite number"))
    }
    fn visit_str<E: de::Error>(self, x: &str) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_string<E: de::Error>(self, x: String) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::from(x)))
    }
    fn visit_unit<E: de::Error>(self) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_none<E: de::Error>(self) -> std::result::Result<Strict, E> {
        Ok(Strict(Value::Null))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> std::result::Result<Strict, A::Error> {
        let mut v = Vec::new();
        while let Some(Strict(x)) = a.next_element()? {
            v.push(x);
        }
        Ok(Strict(Value::Array(v)))
    }
    fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> std::result::Result<Strict, A::Error> {
        let mut m = Map::new();
        while let Some(k) = a.next_key::<String>()? {
            if m.contains_key(&k) {
                return Err(de::Error::custom(format!("duplicate JSON key: {k}")));
            }
            m.insert(k, a.next_value::<Strict>()?.0);
        }
        Ok(Strict(Value::Object(m)))
    }
}
impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        d.deserialize_any(StrictVisitor)
    }
}

fn bytes(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
fn strict(raw: &[u8]) -> Result<Value> {
    serde_json::from_slice::<Strict>(raw)
        .map(|x| x.0)
        .map_err(|e| e.to_string())
}
fn document(raw: &[u8], name: &str) -> Result<Value> {
    let doc = strict(raw)?;
    let lower = std::str::from_utf8(raw)
        .map_err(|e| e.to_string())?
        .to_lowercase();
    for w in BANNED {
        require(
            !lower.contains(w),
            &format!("banned word {w:?} found in {name}"),
        )?;
    }
    Ok(doc)
}
fn text(v: &Value) -> Result<&str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("expected string, got {v}"))
}
fn list(v: &Value) -> Result<&[Value]> {
    v.as_array()
        .map(Vec::as_slice)
        .ok_or("expected array".into())
}
fn object(v: &Value) -> Result<&Map<String, Value>> {
    v.as_object().ok_or("expected object".into())
}

fn order(stages: &Value) -> Result<Vec<String>> {
    let stages = list(stages)?;
    let mut index = BTreeMap::new();
    let mut names = Vec::new();
    for (i, s) in stages.iter().enumerate() {
        let id = text(&s["id"])?;
        require(
            index.insert(id, i).is_none(),
            "duplicate stage ID in execution DAG",
        )?;
        names.push(id)
    }
    let mut edges = vec![vec![]; stages.len()];
    let mut indeg = vec![0usize; stages.len()];
    for (i, s) in stages.iter().enumerate() {
        if let Some(deps) = s.get("depends_on") {
            for d in list(deps)? {
                let j = index
                    .get(text(d)?)
                    .ok_or_else(|| format!("stage {} depends on unknown stage {d}", names[i]))?;
                edges[*j].push(i);
                indeg[i] += 1;
            }
        }
    }
    let mut todo: VecDeque<_> = (0..names.len()).filter(|&i| indeg[i] == 0).collect();
    let mut out = Vec::new();
    while let Some(i) = todo.pop_front() {
        out.push(names[i].to_owned());
        for &j in &edges[i] {
            indeg[j] -= 1;
            if indeg[j] == 0 {
                todo.push_back(j);
            }
        }
    }
    require(out.len() == names.len(), "execution DAG contains a cycle")?;
    Ok(out)
}

// Decimal formatting rounds the binary64 input directly, nearest and ties to even.
// Multiplying by 1000 before rounding would introduce a second rounding.
fn metric(report: &Value, source: &Value) -> Result<()> {
    let raw = source.as_f64().ok_or("missing source metric")?;
    let rounded = format!("{raw:.3}")
        .parse::<f64>()
        .map_err(|e| e.to_string())?;
    require(
        report.as_f64() == Some(rounded),
        &format!("reported metric {report} differs from {rounded}"),
    )
}
fn baseline(report: &Value, source: &Value) -> Result<()> {
    let r = &report["section_2_fixes_and_measured_results"];
    let a = &r["budget_memory_and_thread_provenance"]["exp_a_same_session_interleaved_ab"]
        ["flagships"]["composite_river_s11"]["arms"];
    let orig = &source["exp_a_same_session_flagships"]["composite_river_s11"]["arms"];
    for (key, src) in [
        ("pre_c06", "pre_c06"),
        ("threads_1_default", "q07_threads_1"),
    ] {
        metric(&a[key]["wall_median_s"], &orig[src]["wall_s"]["median"])?;
    }
    let b = &r["exp_b_complete_8_arm_interleaved_ablation"];
    let delta = &source["exp_b_component_ablation_fabric_24h"]["attributed_median_deltas_s"];
    metric(
        &b["component_attribution"]["C06"]["registry_saved_s"],
        &delta["c06_single_thread_registry_saved_s"],
    )?;
    metric(
        &b["component_attribution"]["C08"]["simulation_saved_s"],
        &delta["c08_leave_one_out_simulation_saved_s"],
    )?;
    metric(
        &b["additive_closure"]["total_single_thread_saved_vs_all_ablated_t1_s"],
        &delta["total_single_thread_wall_saved_vs_all_ablated_s"],
    )?;
    let e = &r["exp_c_to_e_signalized_multilaw_fabric_city_and_diagnose_mm"]["exp_e_diagnose_mm"];
    let src = &source["exp_e_diagnose_mm_door_to_leg_attribution"];
    for (k, v) in [
        ("unreachable_doors", &src["doors_unreachable_active"]),
        ("total_doors", &src["doors_total"]),
        (
            "bus_total_no_stop_within_access",
            &src["manifest_bus_attribution"]["bus_total_no_stop_unreachable"],
        ),
        (
            "bus_trips_requested",
            &src["manifest_bus_attribution"]["bus_total_requested"],
        ),
    ] {
        require(v.is_u64() && e[k] == *v, &format!("mismatch on {k}"))?;
    }
    let mut n = 0;
    for row in list(&report["section_4_updated_readiness_matrix"]["rows"])? {
        n += usize::from(text(&row["verdict"])? == "NOT_READY");
    }
    require(n == 2, "NOT_READY row count")
}
fn invariants(root: &Path, tax: &Value) -> Result<()> {
    let inv = &tax["protected_invariants"];
    let raw = bytes(&root.join(text(&inv["plan_json_path"])?))?;
    let active_plan = strict(&raw)?;
    let plan = if matches!(active_plan["version"].as_str(), Some("1.5.0" | "1.5.1" | "1.5.2" | "1.5.3" | "1.5.4" | "1.5.5" | "1.5.6")) {
        require(
            active_plan["acceptance_status"] == "FAILED"
                && active_plan["q09_prior_plan"]
                    == "artifacts/q09_production_release_20261213/PLAN_1_4.json",
            "promoted v1.5.x plan missing retained PLAN_1_4 binding",
        )?;
        let prior_raw = bytes(&root.join("artifacts/q09_production_release_20261213/PLAN_1_4.json"))?;
        require(
            inv["plan_json_sha256"] == sha(&prior_raw),
            "retained PLAN_1_4 SHA-256 mismatch",
        )?;
        strict(&prior_raw)?
    } else {
        require(
            inv["plan_json_sha256"] == sha(&raw),
            "PLAN SHA-256 mismatch",
        )?;
        active_plan
    };
    require(
        plan["acceptance_status"] == "FAILED"
            && inv["plan_json_acceptance_status"] == "FAILED"
            && plan["release_accepted"] == false
            && inv["plan_json_release_accepted"] == false,
        "plan status mismatch",
    )?;
    let generators = object(&inv["rule8_generator_sha256"])?;
    for generator in ["atlas_fabric.rs", "atlas_grow.rs"] {
        let path = format!("crates/metroflow-rust/src/{generator}");
        require(generators.contains_key(&path), "missing Rule 8 generator")?;
    }
    for (rel, expected) in generators {
        require(
            file_sha(&root.join(rel))? == text(expected)?,
            "generator SHA-256 mismatch",
        )?;
    }
    let gate = strict(&bytes(&root.join(text(&inv["q04_scientific_gate_path"])?))?)?;
    require(
        gate["publication_and_backup_pending"].is_boolean()
            && gate["publication_and_backup_pending"] == inv["q04_publication_and_backup_pending"]
            && inv["q04_consumed_files_count"] == object(&gate["consumed_files"])?.len(),
        "Q04 gate mismatch",
    )?;
    let density = strict(&bytes(&root.join(
        "results/city_morphology_20261207/fabric_v2/density_gap_split_7a203fc2.json",
    ))?)?;
    let item = list(&tax["blockers"])?
        .iter()
        .find(|v| v["id"] == "BLK-T1-01")
        .ok_or("missing BLK-T1-01")?;
    for (group, k) in [
        (
            "both_blocks_per_km2_ratio_median_by_family",
            "blocks_per_km2_ratio_median",
        ),
        (
            "own_band_use_over_town_geomean_by_family",
            "own_band_use_over_town_geometric_mean",
        ),
    ] {
        let rows = object(&item["baseline_metrics"][group])?;
        require(rows.len() == 5, "family count mismatch")?;
        for (family, val) in rows {
            metric(val, &density["builds"]["both"]["families"][family][k])?;
        }
    }
    Ok(())
}
fn known_ids(rows: &Value) -> Result<BTreeSet<&str>> {
    let rows = list(rows)?;
    let ids = rows
        .iter()
        .map(|x| text(&x["id"]))
        .collect::<Result<BTreeSet<_>>>()?;
    require(ids.len() == rows.len(), "duplicate ID")?;
    Ok(ids)
}
fn relationships(docs: &BTreeMap<String, Value>) -> Result<Vec<String>> {
    let tax = &docs[FILES[1]];
    let ugd = known_ids(&tax["user_governance_decisions"])?;
    require(
        ugd == BTreeSet::from(["UGD-1", "UGD-2", "UGD-3", "UGD-4"]),
        "wrong UGD set",
    )?;
    let blockers = known_ids(&tax["blockers"])?;
    let mut covered = BTreeSet::new();
    let mut clusters = BTreeSet::new();
    for name in &FILES[2..4] {
        for c in list(&docs[*name]["clusters"])? {
            require(clusters.insert(text(&c["id"])?), "duplicate cluster ID")?;
            for b in list(&c["addresses_blockers"])? {
                require(
                    blockers.contains(text(b)?),
                    "cluster references unknown blocker",
                )?;
                covered.insert(text(b)?);
            }
            for u in list(&c["requires_decisions"])? {
                require(ugd.contains(text(u)?), "cluster references unknown UGD")?;
            }
        }
    }
    require(covered == blockers, "unaddressed blockers")?;
    let stages = &docs[FILES[4]]["stages"];
    let sorted = order(stages)?;
    require(
        clusters.is_subset(&known_ids(stages)?),
        "clusters missing from DAG",
    )?;
    for st in list(stages)? {
        for u in list(&st["blocked_until_user_decisions"])? {
            require(ugd.contains(text(u)?), "stage references unknown UGD")?;
        }
    }
    for (k, src) in [
        ("plan_json_sha256", "plan_json_sha256"),
        ("rule8_generator_sha256", "rule8_generator_sha256"),
        ("origin_main_immutable_sha", "origin_main_sha"),
    ] {
        let v = &docs[FILES[5]]["state_to_verify"][k];
        require(
            !v.is_null() && v == &tax["protected_invariants"][src],
            &format!("handoff mismatch {k}"),
        )?;
    }
    Ok(sorted)
}

fn checked_entry(entry: &Value, name: &str, raw: &[u8]) -> Result<Value> {
    require(
        entry["bytes"] == raw.len(),
        &format!("byte size mismatch on {name}"),
    )?;
    require(
        entry["sha256"] == sha(raw),
        &format!("SHA-256 mismatch on {name}"),
    )?;
    let doc = document(raw, name)?;
    require(
        text(&doc["schema"])? == text(&entry["schema"])?,
        &format!("schema mismatch on {name}"),
    )?;
    Ok(doc)
}
fn verify(root: &Path) -> Result<Value> {
    let dir = root.join(PACKAGE);
    let manifest = bytes(&dir.join("PACKAGE_MANIFEST.json"))?;
    let meta = document(&manifest, "PACKAGE_MANIFEST.json")?;
    let entries = list(&meta["files"])?;
    require(
        meta["schema"] == "metroflow_q08_design_package_manifest_v1"
            && entries.len() == FILES.len()
            && meta["file_count"] == entries.len(),
        "wrong manifest schema or file count",
    )?;
    let mut docs = BTreeMap::new();
    let mut total = 0;
    let mut checked = 0;
    for entry in entries {
        let name = text(&entry["filename"])?;
        require(
            FILES.contains(&name) && !docs.contains_key(name),
            "unknown or duplicate document",
        )?;
        let raw = bytes(&dir.join(name))?;
        docs.insert(name.to_owned(), checked_entry(entry, name, &raw)?);
        total += raw.len();
        checked += 4;
    }
    require(
        meta["total_payload_bytes"] == total,
        "total payload mismatch",
    )?;
    total += manifest.len();
    require(total <= MAX, "design package exceeds size guardrail")?;
    checked += 3;
    let reference = strict(&bytes(&root.join(
        "results/q06_convergence_20261208/u06_verified_ablation_and_readiness.json",
    ))?)?;
    baseline(&docs[FILES[0]], &reference)?;
    checked += 10;
    let tax = &docs[FILES[1]];
    invariants(root, tax)?;
    checked += 17;
    let sorted = relationships(&docs)?;
    checked += 12;
    Ok(
        json!({"checked":checked,"files_verified":entries.len()+1,"total_bytes":total,"max_bytes":MAX,
        "blockers_covered":list(&tax["blockers"])?.len(),"ugd_count":list(&tax["user_governance_decisions"])?.len(),"dag_order":sorted}),
    )
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [mode, path] if mode == "--load" => println!("{}", strict(&bytes(Path::new(path))?)?),
        [mode, path] if mode == "--sha256" => println!("{}", json!(file_sha(Path::new(path))?)),
        [mode, path] if mode == "--json" => println!("{}", verify(Path::new(path))?),
        [mode] if mode == "--dag" => {
            let mut raw = Vec::new();
            io::stdin()
                .read_to_end(&mut raw)
                .map_err(|e| e.to_string())?;
            println!("{}", json!(order(&strict(&raw)?)?));
        }
        [] | [_] => {
            let r = verify(Path::new(args.first().map_or(".", String::as_str)))?;
            println!("q08_validate_design_package OK: {} assertions passed across {} JSON files ({} <= {} B); blockers={}/8, ugds={}, dag_stages={} acyclic",r["checked"],r["files_verified"],r["total_bytes"],r["max_bytes"],r["blockers_covered"],r["ugd_count"],list(&r["dag_order"])?.len());
        }
        _ => return Err("usage: metroflow-q08-validate-design [REPO_ROOT]".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn committed_design() {
        let v = verify(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .as_path(),
        )
        .unwrap();
        assert_eq!(v["checked"], 66);
        assert_eq!(v["files_verified"], 7);
        assert_eq!(v["blockers_covered"], 8);
        assert_eq!(v["ugd_count"], 4);
        let ids = list(&v["dag_order"]).unwrap();
        assert_eq!(ids.first().unwrap(), "D00");
        assert_eq!(ids.last().unwrap(), "B01");
    }
    #[test]
    fn reject_even_nested_duplicates() {
        assert!(strict(br#"{"outer":[{"key":1,"\u006bey":2}]}"#)
            .unwrap_err()
            .contains("duplicate JSON key"));
        assert!(strict(br#"{"x":null,"x":0}"#).is_err());
    }
    #[test]
    fn reject_hash_size_and_resealed_prose() {
        let doc = br#"{"schema":"s","note":"DELVE"}"#;
        let mut info = json!({"schema":"s","sha256":sha(doc),"bytes":doc.len()});
        assert!(checked_entry(&info, "test", doc)
            .unwrap_err()
            .contains("banned word"));
        info["sha256"] = json!(sha(b"other"));
        assert!(checked_entry(&info, "test", doc)
            .unwrap_err()
            .contains("SHA-256 mismatch"));
        info["bytes"] = json!(0);
        assert!(checked_entry(&info, "test", doc)
            .unwrap_err()
            .contains("byte size mismatch"));
    }
    #[test]
    fn dag_order_cycle_missing_and_duplicate() {
        assert!(
            order(&json!([{"id":"A","depends_on":["B"]},{"id":"B","depends_on":["A"]}]))
                .unwrap_err()
                .contains("cycle")
        );
        assert!(order(&json!([{"id":"A","depends_on":["B"]}])).is_err());
        assert!(order(&json!([{"id":"A"},{"id":"A"}])).is_err());
        assert_eq!(
            order(&json!([{"id":"C","depends_on":["A"]},{"id":"A"},{"id":"B"}])).unwrap(),
            ["A", "B", "C"]
        );
    }
    #[test]
    fn exact_decimal_half_rounds_to_even() {
        metric(&json!(0.062), &json!(0.0625)).unwrap();
        metric(&json!(0.188), &json!(0.1875)).unwrap();
        assert!(metric(&Value::Null, &Value::Null).is_err());
    }
}
