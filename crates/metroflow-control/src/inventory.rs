//! An auditable language inventory. Counts bytes, not unproved semantic parity.
use crate::{require, sha, Result};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path, process::Command};
fn classify(p: &str) -> &'static str {
    if p.ends_with(".rs") && p.starts_with("crates/") {
        "rust_source"
    } else if p.starts_with("frontend/") && p.ends_with(".py") {
        "isolated_frontend"
    } else if p.starts_with("src/metroflow/v1/")
        && matches!(
            p.rsplit('/').next(),
            Some("__main__.py" | "native_cli.py" | "__init__.py")
        )
    {
        "legacy_cli_adapter_with_oracle"
    } else if p == "src/metroflow/ui/akm_receipts.py" {
        "receipt_presentation"
    } else if p.starts_with("src/metroflow/ui/") || p.starts_with("src/metroflow/viz/") {
        "legacy_ui_needs_consumer_review"
    } else if p.starts_with("src/") && p.ends_with(".py") {
        "legacy_science_or_support_not_certified_ported"
    } else if p.starts_with("tests/") {
        "reference_or_regression_test"
    } else if p.starts_with("artifacts/") {
        "archived_independent_oracle"
    } else if p.starts_with("tools/") {
        "historical_tool_or_oracle_needs_consumer_review"
    } else {
        "other_source"
    }
}
pub fn audit(root: &Path) -> Result<Value> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .map_err(|e| e.to_string())?;
    require(out.status.success(), "git inventory failed")?;
    let names = String::from_utf8(out.stdout).map_err(|e| e.to_string())?;
    let mut rows = Vec::new();
    let mut totals: BTreeMap<(&str, &str), (u64, u64, u64)> = BTreeMap::new();
    for p in names
        .split('\0')
        .filter(|p| p.ends_with(".rs") || p.ends_with(".py") || p.ends_with(".ipynb"))
    {
        let b = std::fs::read(root.join(p)).map_err(|e| format!("{p}: {e}"))?;
        let lang = if p.ends_with(".rs") {
            "Rust"
        } else if p.ends_with(".py") {
            "Python"
        } else {
            "Notebook"
        };
        let role = classify(p);
        let lines = b.iter().filter(|&&x| x == b'\n').count() as u64;
        let c = totals.entry((lang, role)).or_default();
        c.0 += 1;
        c.1 += b.len() as u64;
        c.2 += lines;
        rows.push(json!({"path":p,"language":lang,"role":role,"bytes":b.len(),"newline_count":lines,"sha256":sha(&b)}));
    }
    let groups:Vec<_>=totals.into_iter().map(|((language,role),(files,bytes,lines))|json!({"language":language,"role":role,"files":files,"bytes":bytes,"newline_count":lines})).collect();
    Ok(
        json!({"schema":"metroflow_language_inventory_v1","scope":"tracked current source bytes and conservative role classification; not Linguist percentage or proof of all legacy parity","groups":groups,"files":rows}),
    )
}
