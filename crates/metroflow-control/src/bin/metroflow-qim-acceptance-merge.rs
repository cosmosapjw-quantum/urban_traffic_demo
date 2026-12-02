//! Merge independently executed (case-scoped) native campaigns and apply the registered predicate.
use metroflow_control::qim_plan::{validate_acceptance, CANDIDATE_SPEC, CASES, MATRIX_SHA};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, error::Error, fs, path::PathBuf};

fn merge(paths: &[PathBuf]) -> Result<Value, Box<dyn Error>> {
    if paths.len() != CASES.len() {
        return Err("provide exactly three independent case acceptance.json files".into());
    }
    let mut base: Option<Value> = None;
    let mut cases = BTreeMap::new();
    let mut sources = BTreeMap::new();
    let mut unchanged = true;
    for path in paths {
        let bytes = fs::read(path)?;
        let report: Value = serde_json::from_slice(&bytes)?;
        let id = report["scope"].as_str().ok_or("missing case scope")?;
        let rows = report["cases"].as_array().ok_or("missing case")?;
        if !CASES.contains(&id)
            || rows.len() != 1
            || rows[0]["case"] != id
            || report["schema"] != "metroflow_qim_acceptance_v1"
            || report["matrix_sha256"] != MATRIX_SHA
            || report["candidate_spec"] != CANDIDATE_SPEC
            || report["release_accepted"] != false
            || report["original_exact_credit"] != 0
        {
            return Err(format!("invalid case scope or authority for {}", path.display()).into());
        }
        let stable = report["input_identity_unchanged"]
            .as_bool()
            .ok_or("missing hash check")?;
        let pass = matches!(rows[0]["status"].as_str(), Some("VERIFIED_SCOPED"));
        if report["status"]
            != if pass && stable {
                "VERIFIED_SCOPED"
            } else {
                "FAILED"
            }
        {
            return Err("case status disagrees with its enclosing campaign".into());
        }
        unchanged &= stable;
        if let Some(previous) = &base {
            for key in ["plan_sha256", "executables", "contract_revision"] {
                if report[key] != previous[key] {
                    return Err(format!("mixed campaigns: {key}").into());
                }
            }
        }
        if cases.insert(id.to_owned(), rows[0].clone()).is_some() {
            return Err("duplicate case".into());
        }
        sources.insert(id.to_owned(), format!("{:x}", Sha256::digest(&bytes)));
        if base.is_none() {
            base = Some(report);
        }
    }
    let mut overall = base.ok_or("empty campaign")?;
    let ordered = CASES
        .iter()
        .map(|&c| cases.remove(c).ok_or("missing case"))
        .collect::<Result<Vec<_>, _>>()?;
    let pass = unchanged && ordered.iter().all(|c| c["status"] == "VERIFIED_SCOPED");
    overall["cases"] = json!(ordered);
    overall["scope"] = json!("all");
    overall["status"] = json!(if pass { "VERIFIED_SCOPED" } else { "FAILED" });
    overall["input_identity_unchanged"] = json!(unchanged);
    overall["scoped_campaign_sha256"] = json!(sources);
    validate_acceptance(&overall)?;
    Ok(overall)
}
fn main() -> Result<(), Box<dyn Error>> {
    let paths: Vec<_> = env::args_os().skip(1).map(PathBuf::from).collect();
    serde_json::to_writer_pretty(std::io::stdout().lock(), &merge(&paths)?)?;
    println!();
    Ok(())
}
