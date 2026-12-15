//! Evidence admission for scoped Q03; the historical acceptance remains unchanged.
use crate::{
    file_sha,
    qim_acceptance::{count, number},
    qim_plan as plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
};
const PRIOR_SHA: &str = "f05bdaf6cba62f4449d213692b5fd6a00f9009c93a003f89b10dbf0e576d9193";
const SOURCE_PATHS: [&str; 9] = [
    "crates/metroflow-control/src/lib.rs",
    "crates/metroflow-control/src/main.rs",
    "crates/metroflow-control/src/qim_plan.rs",
    "crates/metroflow-control/src/qim_acceptance.rs",
    "crates/metroflow-control/src/q03_campaign.rs",
    "crates/metroflow-control/src/q03_gate.rs",
    "crates/metroflow-rust/src/bin/metroflow-qim-mode-next.rs",
    "crates/metroflow-rust/src/bin/qim_joint_choice/mod.rs",
    "crates/metroflow-rust/src/bin/qim_joint_choice/certificate.rs",
];
fn hash(v: &Value) -> bool {
    v.as_str().is_some_and(|s| {
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
fn file(root: &Path, r: &Value) -> Result<PathBuf> {
    let name = r["path"].as_str().ok_or("Q03 evidence path")?;
    require(
        !name.is_empty()
            && Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        "Q03 evidence must be repo-relative",
    )?;
    let p = root.join(name);
    require(
        hash(&r["sha256"]) && file_sha(&p)? == r["sha256"].as_str().unwrap(),
        "Q03 evidence hash mismatch",
    )?;
    Ok(p)
}
fn evidence(root: &Path, r: &Value) -> Result<Value> {
    read_json(&file(root, r)?)
}
fn num(v: &Value) -> Result<f64> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or("invalid Q03 numeric evidence".into())
}
fn identity(v: &Value) -> Result<()> {
    require(
        [
            "manifest_sha256",
            "mm_sha256",
            "day_sha256",
            "access_sha256",
            "schedule_identity",
            "static_identity",
            "mm_identity",
        ]
        .iter()
        .all(|k| hash(&v[k])),
        "incomplete causal identity",
    )
}
fn fates(v: &Value, a: f64) -> Result<()> {
    let n = |k| count(&v[k], k);
    let r = n("requested")?;
    let sum = ["completed", "unreachable", "unfinished", "unsupported"]
        .iter()
        .try_fold(0u64, |s, k| {
            s.checked_add(n(k)?).ok_or("fate overflow".to_owned())
        })?;
    require(
        r == sum
            && n("stranded")? <= n("unfinished")?
            && n("unsupported")? == 0
            && (r as f64 - a).abs() <= 1. + 1e-9,
        "Q03 fate or requested-person contract",
    )
}
fn epoch(e: &Value) -> Result<()> {
    require(
        e["passed"] == true
            && e["common_prior_observation"] == true
            && e["fixed_service_preserved"] == true,
        "Q03 adaptive step failed",
    )?;
    identity(&e["prior"])?;
    identity(&e["next"])?;
    for k in [
        "joint_update_sha256",
        "capacity_update_sha256",
        "access_audit_sha256",
    ] {
        require(hash(&e[k]), "Q03 adaptive evidence digest missing")?;
    }
    let p = &e["provisional_comparison"];
    let c = &e["capacity_comparison"];
    let t = &e["total_comparison"];
    for x in [p, c, t] {
        require(
            x["fixed_fields_preserved"] == true,
            "Q03 fixed manifest fields changed",
        )?;
    }
    let a = num(&c["outward_persons"])?;
    require(
        a > 0. && num(&p["outward_persons"])? == a && num(&t["outward_persons"])? == a,
        "Q03 person mass mismatch",
    )?;
    fates(&e["before_fates"], a)?;
    fates(&e["after_fates"], a)?;
    require(
        (num(&e["fluid_people"])? - 2. * a).abs() < 1e-5,
        "Q03 fluid demand ledger",
    )?;
    let cap = &e["capacity"];
    let cert = &e["composition_certificate"];
    let d = num(&cap["demand"])?;
    let tol = num(&cap["absolute_tolerance_persons"])?;
    let moved = num(&cap["moved_persons"])?;
    let l1 = num(&cap["l1_persons"])?;
    let tv = num(&c["joint_tv"])?;
    require(
        cap["passed"] == true
            && d > 0.
            && d <= num(&cap["capacity"])?
            && tol == 1e-10 * d
            && num(&cap["after_excess_persons"])? <= tol
            && num(&cap["max_row_residual_persons"])? <= tol
            && (l1 - 2. * moved).abs() <= tol,
        "Q03 capacity arithmetic",
    )?;
    require(
        cert["passed"] == true
            && cert["nonwork_factors_unchanged"] == true
            && num(&c["mode_tv"])? == 0.
            && num(&c["time_tv"])? == 0.
            && (tv - l1 / (2. * a)).abs() <= 1e-12
            && (tv - moved / a).abs() <= tol / (2. * a) + 1e-12
            && num(&t["joint_tv"])? <= num(&p["joint_tv"])? + tv + 1e-10,
        "Q03 composition arithmetic",
    )?;
    let r = &e["day_resource"];
    require(
        number(&r["wall_s"], "adaptive wall")? > 0.
            && num(&r["wall_s"])? <= plan::WALL_S as f64
            && num(&r["peak_rss_bytes"])? > 0.
            && num(&r["peak_rss_bytes"])? <= plan::BYTES as f64
            && hash(&r["execution_sha256"]),
        "Q03 adaptive resource evidence",
    )
}
fn binding<'a>(b: &'a [Value], case: &str, i: usize) -> Result<&'a Value> {
    let found = b
        .iter()
        .filter(|x| x["case"] == case && x["epoch"] == i)
        .collect::<Vec<_>>();
    require(
        found.len() == 1,
        "Q03 manifest binding missing or duplicate",
    )?;
    Ok(found[0])
}
fn chain(c: &Value, b: &[Value]) -> Result<()> {
    let cases = c["cases"].as_array().ok_or("Q03 cases")?;
    require(
        cases.len() == 3 && b.len() == 9,
        "Q03 complete city/manifest inventory",
    )?;
    for (case, id) in cases.iter().zip(plan::CASES) {
        require(
            case["case"] == id && case["status"] == "VERIFIED_SCOPED",
            "Q03 case order or status",
        )?;
        let days = case["adaptive_days"]
            .as_array()
            .ok_or("Q03 adaptive days")?;
        require(days.len() == 3, "Q03 needs three causal days")?;
        let mut previous = &case["initial"];
        identity(previous)?;
        for (i, e) in days.iter().enumerate() {
            require(
                e["epoch"] == i + 1 && &e["prior"] == previous,
                "Q03 causal prior day/order mismatch",
            )?;
            if i > 0 {
                require(
                    e["before_fates"] == days[i - 1]["after_fates"],
                    "Q03 causal fate discontinuity",
                )?;
            }
            epoch(e)?;
            let bind = binding(b, id, i + 1)?;
            require(
                bind["prior_manifest_sha256"] == e["prior"]["manifest_sha256"]
                    && bind["next_manifest_sha256"] == e["next"]["manifest_sha256"]
                    && hash(&bind["joint_manifest_sha256"]),
                "Q03 intermediate manifest binding",
            )?;
            previous = &e["next"];
        }
        require(
            &case["final_input"] == previous,
            "Q03 final input does not follow adaptive day",
        )?;
        let a = &case["candidate_acceptance"];
        require(
            a["status"] == "VERIFIED_SCOPED"
                && a["input_kind"] == "supplied_q03_candidate"
                && a["source_manifest_sha256"] == previous["manifest_sha256"]
                && a["source_mm_sha256"] == previous["mm_sha256"]
                && a["inputs"]["manifest_dt5_sha256"] == previous["manifest_sha256"]
                && a["inputs"]["mm_dt5_sha256"] == previous["mm_sha256"]
                && hash(&case["candidate_acceptance_sha256"]),
            "Q03 final adapted acceptance input mismatch",
        )?;
    }
    plan::validate_acceptance(
        &json!({"cases":cases.iter().map(|v|v["candidate_acceptance"].clone()).collect::<Vec<_>>(),
        "status":"VERIFIED_SCOPED","input_identity_unchanged":true,"plan_sha256":c["plan_sha256"],
        "contract_revision":c["contract_version"],"executables":c["executables"],"original_exact_credit":0}),
    )
}
fn dense(c: &Value, o: &Value, b: &[Value], campaign_sha: &Value) -> Result<()> {
    require(
        o["passed"] == true
            && o["campaign_sha256"] == *campaign_sha
            && num(&o["absolute_tolerance"])? == 5e-12,
        "Q03 dense oracle identity/tolerance",
    )?;
    let rows = o["comparisons"].as_array().ok_or("Q03 dense comparisons")?;
    require(rows.len() == 27, "Q03 needs all 27 dense comparisons")?;
    let mut seen = BTreeSet::new();
    for row in rows {
        let case = row["case"].as_str().ok_or("oracle case")?;
        let i = row["epoch"]
            .as_u64()
            .filter(|i| (1..=3).contains(i))
            .ok_or("oracle epoch")? as usize;
        let label = row["comparison"].as_str().ok_or("oracle comparison")?;
        let ci = plan::CASES
            .iter()
            .position(|&x| x == case)
            .ok_or("foreign oracle case")?;
        let e = &c["cases"][ci]["adaptive_days"][i - 1];
        let bind = binding(b, case, i)?;
        let (field, from, to) = match label {
            "joint" => (
                "provisional_comparison",
                &bind["prior_manifest_sha256"],
                &bind["joint_manifest_sha256"],
            ),
            "capacity" => (
                "capacity_comparison",
                &bind["joint_manifest_sha256"],
                &bind["next_manifest_sha256"],
            ),
            "total" => (
                "total_comparison",
                &bind["prior_manifest_sha256"],
                &bind["next_manifest_sha256"],
            ),
            _ => return Err("unknown dense comparison".into()),
        };
        require(
            seen.insert((case, i, label))
                && row["source_manifest_sha256"] == *from
                && row["target_manifest_sha256"] == *to,
            "duplicate or foreign dense oracle inputs",
        )?;
        require(
            num(&row["native_tv"])? == num(&e[field]["joint_tv"])?
                && (num(&row["dense_tv"])? - num(&row["native_tv"])?).abs() <= 5e-12
                && num(&row["absolute_error"])? <= 5e-12
                && row["dense_terms"] == e[field]["dense_terms"],
            "dense oracle disagreement or coverage mismatch",
        )?;
    }
    Ok(())
}
fn parity(c: &Value, p: &Value, b: &[Value]) -> Result<()> {
    require(
        p["all_factors_match_single_update"] == true,
        "Q03 factor parity failed",
    )?;
    let rows = p["bindings"].as_array().ok_or("factor parity bindings")?;
    require(rows.len() == 3, "factor parity case inventory")?;
    for (i, id) in plan::CASES.iter().enumerate() {
        let found = rows.iter().filter(|r| r["case"] == *id).collect::<Vec<_>>();
        require(found.len() == 1, "factor parity duplicate or missing case")?;
        let r = found[0];
        for k in [
            "manifest_sha256",
            "mm_sha256",
            "day_sha256",
            "access_sha256",
        ] {
            require(
                r["source"][k] == c["cases"][i]["initial"][k],
                "factor parity source changed",
            )?;
        }
        require(
            r["joint_manifest_sha256"] == binding(b, id, 1)?["joint_manifest_sha256"]
                && ["mode", "time", "destination"]
                    .iter()
                    .all(|k| hash(&r["single_manifest_sha256"][k])),
            "factor parity output identity missing",
        )?;
    }
    Ok(())
}
fn promotion(old: &Value, p: &Value) -> Result<()> {
    let mut expected = old.clone();
    expected["version"] = json!("1.2.0");
    expected["nodes"][2]["status"] = json!("VERIFIED_SCOPED");
    for k in [
        "q03_prior_plan",
        "q03_prior_plan_sha256",
        "q03_evidence",
        "q03_evidence_sha256",
    ] {
        expected[k] = p[k].clone();
    }
    require(
        expected == *p,
        "Q03 promotion changed historical contract or unrelated node",
    )
}

pub fn validate(root: &Path, p: &Value) -> Result<()> {
    validate_with_sources(root, p, root)
}

/// Preserve the exact historical producer source after a later plan consumer
/// evolves. Every inventory path/hash is checked under one private fixed root;
/// all Q03 evidence, promotion and numerical predicates remain unchanged.
pub(crate) fn validate_retained(root: &Path, p: &Value) -> Result<()> {
    let retained = root.join("artifacts/qim_q04_entry_closure_20261204/C09/q03_source");
    validate_with_sources(root, p, &retained)
}

fn validate_with_sources(root: &Path, p: &Value, source_root: &Path) -> Result<()> {
    let old = evidence(
        root,
        &json!({"path":p["q03_prior_plan"],"sha256":p["q03_prior_plan_sha256"]}),
    )?;
    require(
        p["q03_prior_plan_sha256"] == PRIOR_SHA && old["version"] == "1.1.0",
        "Q03 prior contract identity",
    )?;
    promotion(&old, p)?;
    let gate = evidence(
        root,
        &json!({"path":p["q03_evidence"],"sha256":p["q03_evidence_sha256"]}),
    )?;
    require(
        gate["schema"] == "metroflow_qim_q03_gate_v1"
            && gate["scope"] == "factorized_lagged_joint_choice_with_fluid_work_capacity"
            && gate["prior_plan_sha256"] == PRIOR_SHA,
        "Q03 evidence scope/parent",
    )?;
    let c = evidence(root, &gate["campaign"])?;
    require(
        c["schema"] == "metroflow_qim_q03_campaign_v1"
            && c["scope"] == "all"
            && c["status"] == "VERIFIED_SCOPED"
            && c["passed"] == true
            && c["adaptive_steps"] == 3
            && c["theta_s"] == 7200
            && c["relaxation"].as_f64() == Some(0.5)
            && c["matrix_sha256"] == plan::MATRIX_SHA
            && c["plan_sha256"] == PRIOR_SHA
            && c["contract_version"] == "1.1.0"
            && c["candidate_spec"] == plan::CANDIDATE_SPEC
            && c["source_files_unchanged"] == true
            && c["release_accepted"] == false
            && c["original_exact_credit"] == 0
            && hash(&c["controller_sha256"])
            && [
                "metroflow-frozen-prepare",
                "metroflow-qim-mm-prepare",
                "metroflow-qim-run",
                "metroflow-qim-access-audit",
                "metroflow-qim-mode-next",
                "metroflow-qim-work-balance",
            ]
            .iter()
            .all(|k| hash(&c["executables"][k])),
        "Q03 campaign contract or execution identity",
    )?;
    let bindings = gate["manifest_bindings"]
        .as_array()
        .ok_or("Q03 manifest bindings")?;
    chain(&c, bindings)?;
    let o = evidence(root, &gate["dense_oracle"])?;
    dense(&c, &o, bindings, &gate["campaign"]["sha256"])?;
    require(
        o["source_script_sha256"]
            == file_sha(&root.join("artifacts/qim_q03_closure_20261203/dense_product_oracle.py"))?,
        "dense oracle script changed",
    )?;
    let f = evidence(root, &gate["factor_parity"])?;
    parity(&c, &f, bindings)?;
    if !f["source_script_sha256"].is_null() {
        require(
            f["source_script_sha256"]
                == file_sha(
                    &root.join("artifacts/qim_q03_closure_20261203/factor_parity_oracle.py"),
                )?,
            "factor oracle script changed",
        )?;
    }
    let inventory = evidence(root, &gate["source_inventory"])?;
    let mut paths = BTreeSet::new();
    for item in inventory.as_array().ok_or("Q03 source inventory array")? {
        file(source_root, item)?;
        require(
            paths.insert(item["path"].as_str().ok_or("source path")?),
            "duplicate Q03 source inventory",
        )?;
    }
    require(
        SOURCE_PATHS.iter().all(|p| paths.contains(p)),
        "Q03 source inventory is incomplete",
    )?;
    require(
        gate["implementation_audit"]["source_inventory_sha256"]
            == gate["source_inventory"]["sha256"],
        "Q03 implementation audit source is stale",
    )?;
    for key in ["theory_audit", "implementation_audit"] {
        let review = &gate[key];
        file(root, review)?;
        require(
            review["verdict"] == "PASS_SCOPED"
                && review["open_blockers"] == 0
                && review["repair_rounds"].as_u64().is_some_and(|n| n <= 5),
            "Q03 audit remains blocked or exceeds repair scope",
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    // Reuse an actual accepted numerical receipt; only the causal wrapper is synthetic.
    #[rustfmt::skip]
    fn fixture() -> (Value,Vec<Value>,Value) {
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let base=read_json(&root.join("artifacts/qim_kw_primary_20261202/acceptance/amended_1_1.json")).unwrap();
        let h="a".repeat(64); let mut cases=Vec::new(); let mut binds=Vec::new(); let mut comparisons=Vec::new();
        for id in plan::CASES {
            let mut accept=base["cases"].as_array().unwrap().iter().find(|v|v["case"]==id).unwrap().clone();
            let a=if id==plan::COASTAL_CASE {50000.} else {60000.};
            let ids=|i:usize|json!({"manifest_sha256":crate::sha(format!("{id}-m{i}").as_bytes()),
                "mm_sha256":crate::sha(format!("{id}-s{i}").as_bytes()),"day_sha256":crate::sha(format!("{id}-d{i}").as_bytes()),
                "access_sha256":crate::sha(format!("{id}-a{i}").as_bytes()),"schedule_identity":h,"static_identity":h,"mm_identity":h});
            let initial=ids(0);let mut prior=initial.clone();let mut days=Vec::new();
            for i in 1..=3 {
                let mut next=ids(i);
                if i==3 {next["manifest_sha256"]=accept["inputs"]["manifest_dt5_sha256"].clone();next["mm_sha256"]=accept["inputs"]["mm_dt5_sha256"].clone();}
                let bind=json!({"case":id,"epoch":i,"prior_manifest_sha256":prior["manifest_sha256"],
                    "joint_manifest_sha256":crate::sha(format!("{id}-j{i}").as_bytes()),"next_manifest_sha256":next["manifest_sha256"]});
                let diag=json!({"fixed_fields_preserved":true,"outward_persons":a,"joint_tv":0.,"mode_tv":0.,"time_tv":0.,"dense_terms":1});
                let f=json!({"requested":a,"completed":a,"unfinished":0,"unreachable":0,"unsupported":0,"stranded":0});
                days.push(json!({"epoch":i,"passed":true,"common_prior_observation":true,"fixed_service_preserved":true,
                    "prior":prior,"next":next,"before_fates":f,"after_fates":f,"fluid_people":2.*a,
                    "joint_update_sha256":h,"capacity_update_sha256":h,"access_audit_sha256":h,
                    "provisional_comparison":diag,"capacity_comparison":diag,"total_comparison":diag,
                    "capacity":{"passed":true,"demand":40000.,"capacity":40000.,"absolute_tolerance_persons":1e-10*40000.,
                        "moved_persons":0.,"l1_persons":0.,"after_excess_persons":0.,"max_row_residual_persons":0.},
                    "composition_certificate":{"passed":true,"nonwork_factors_unchanged":true},
                    "day_resource":{"wall_s":1.,"peak_rss_bytes":1.,"execution_sha256":h}}));
                for label in ["joint","capacity","total"] {
                    let (from,to)=match label {"joint"=>(&bind["prior_manifest_sha256"],&bind["joint_manifest_sha256"]),
                        "capacity"=>(&bind["joint_manifest_sha256"],&bind["next_manifest_sha256"]),
                        _=>(&bind["prior_manifest_sha256"],&bind["next_manifest_sha256"])};
                    comparisons.push(json!({"case":id,"epoch":i,"comparison":label,"source_manifest_sha256":from,
                        "target_manifest_sha256":to,"native_tv":"0","dense_tv":"0","absolute_error":"0","dense_terms":1}));
                }
                binds.push(bind);prior=next;
            }
            accept["input_kind"]=json!("supplied_q03_candidate");
            accept["source_manifest_sha256"]=prior["manifest_sha256"].clone();accept["source_mm_sha256"]=prior["mm_sha256"].clone();
            cases.push(json!({"case":id,"status":"VERIFIED_SCOPED","initial":initial,"adaptive_days":days,
                "final_input":prior,"candidate_acceptance":accept,"candidate_acceptance_sha256":h}));
        }
        (json!({"cases":cases,"plan_sha256":PRIOR_SHA,"contract_version":"1.1.0","executables":base["executables"]}),
            binds,json!({"passed":true,"campaign_sha256":h,"absolute_tolerance":"5e-12","comparisons":comparisons}))
    }
    #[test]
    fn causal_chain_rejects_wrong_day_order_and_partial_acceptance() {
        let (good, b, _) = fixture();
        chain(&good, &b).unwrap();
        let mut c = good.clone();
        c["cases"][0]["adaptive_days"][1]["prior"]["day_sha256"] = json!("b".repeat(64));
        assert!(chain(&c, &b).unwrap_err().contains("prior day/order"));
        let mut c = good.clone();
        c["cases"][0]["adaptive_days"]
            .as_array_mut()
            .unwrap()
            .swap(0, 1);
        assert!(chain(&c, &b).is_err());
        let mut c = good.clone();
        c["cases"].as_array_mut().unwrap().swap(0, 1);
        assert!(chain(&c, &b).is_err());
        let mut c = good.clone();
        c["cases"][0]["candidate_acceptance"]["status"] = json!("FAILED");
        assert!(chain(&c, &b).is_err());
        let mut c = good;
        c["cases"][0]["candidate_acceptance"]["full_runs"]
            .as_array_mut()
            .unwrap()
            .pop();
        assert!(chain(&c, &b).is_err());
    }
    #[test]
    fn dense_inventory_rejects_missing_duplicate_or_foreign_inputs() {
        let (c, b, good) = fixture();
        let h = json!("a".repeat(64));
        dense(&c, &good, &b, &h).unwrap();
        let mut o = good.clone();
        o["comparisons"].as_array_mut().unwrap().pop();
        assert!(dense(&c, &o, &b, &h).is_err());
        let mut o = good.clone();
        o["comparisons"][1] = o["comparisons"][0].clone();
        assert!(dense(&c, &o, &b, &h).is_err());
        let mut o = good.clone();
        o["comparisons"][0]["source_manifest_sha256"] = json!("b".repeat(64));
        assert!(dense(&c, &o, &b, &h).is_err());
        let mut o = good;
        o["comparisons"][0]["native_tv"] = json!("0.1");
        assert!(dense(&c, &o, &b, &h).is_err());
    }
    #[test]
    fn promotion_preserves_historical_failure_and_other_nodes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let old =
            read_json(&root.join("artifacts/qim_q03_closure_20261203/PLAN_1_1.json")).unwrap();
        let mut p = old.clone();
        p["version"] = json!("1.2.0");
        p["nodes"][2]["status"] = json!("VERIFIED_SCOPED");
        for k in [
            "q03_prior_plan",
            "q03_prior_plan_sha256",
            "q03_evidence",
            "q03_evidence_sha256",
        ] {
            p[k] = Value::Null;
        }
        promotion(&old, &p).unwrap();
        p["acceptance_status"] = json!("VERIFIED_SCOPED");
        assert!(promotion(&old, &p).is_err());
        p["acceptance_status"] = old["acceptance_status"].clone();
        p["nodes"][3]["status"] = json!("READY");
        assert!(promotion(&old, &p).is_err());
    }
    #[test]
    fn evidence_rejects_changed_bytes() {
        let root = std::env::temp_dir().join(format!(
            "q03-gate-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("e.json"), b"{}").unwrap();
        let r = json!({"path":"e.json","sha256":file_sha(&root.join("e.json")).unwrap()});
        file(&root, &r).unwrap();
        std::fs::write(root.join("e.json"), b"[]").unwrap();
        assert!(file(&root, &r).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recorded_q03_campaign_and_factor_evidence_bind() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/qim_q03_closure_20261203");
        let c = read_json(&dir.join("C08_campaign.json")).unwrap();
        let bindings = read_json(&dir.join("C07_manifest_bindings.json")).unwrap();
        let b = bindings.as_array().unwrap();
        chain(&c, b).unwrap();
        let f = read_json(&dir.join("C07_bound_factor_parity.json")).unwrap();
        parity(&c, &f, b).unwrap();
    }
}
