//! Read-only inventory join for the frozen Q04 scientific gate.
//! No extraction or recovery. Listing a digest does not verify a payload.
use metroflow_control::{file_sha, sha};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    process::Command,
};
type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[path = "../../../metroflow-rust/src/bin/qim_adaptive_growth/strict_json.rs"]
mod strict_json;
const GATE: &str = "artifacts/qim_q04_entry_closure_20261204/C09/completion/SCIENTIFIC_GATE.json";
const PIN: &str = "f2b65e6149d8c852cdab5f8e2481e99c9203dbb2b1330ec2d82f416ca1220eca";
type Set = BTreeSet<String>;

fn digest(s: &str) -> R<&str> {
    if s.len() != 64
        || !s
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    {
        return Err("invalid lowercase SHA-256".into());
    }
    Ok(s)
}
fn relative(name: &str) -> R<()> {
    if name.split('/').any(|c| matches!(c, "" | "." | "..")) || name.chars().any(char::is_control) {
        return Err("non-canonical inventory key".into());
    }
    Ok(())
}
fn read_list(input: &str, zip: bool) -> R<Set> {
    let mut keys = BTreeSet::new();
    let mut values = Set::new();
    for row in input.lines() {
        let (hash, name) = if zip {
            let Some(s) = row.strip_prefix("objects/") else {
                continue;
            };
            (s, row)
        } else {
            row.split_once("  ")
                .ok_or("expected SHA-256, two spaces and a relative path")?
        };
        relative(name)?;
        if !keys.insert(name) {
            return Err("duplicate inventory path".into());
        }
        values.insert(digest(hash)?.to_owned());
    }
    if values.is_empty() {
        return Err("empty inventory".into());
    }
    Ok(values)
}
fn members(entries: &Value) -> R<Set> {
    let mut values = Set::new();
    for (name, row) in entries.as_object().ok_or("expected inventory object")? {
        relative(name)?;
        row["bytes"].as_u64().ok_or("invalid size")?;
        values.insert(digest(row["sha256"].as_str().ok_or("missing member hash")?)?.to_owned());
    }
    if values.is_empty() {
        return Err("empty inventory".into());
    }
    Ok(values)
}
fn listing_hash(hashes: &Set) -> String {
    let mut text = String::new();
    for h in hashes {
        text.push_str(h);
        text.push('\n');
    }
    sha(text.as_bytes())
}
fn inventory(dir: &Path) -> R<(Set, Value)> {
    let mut all = Set::new();
    let mut inputs = json!({});
    let mut add = |label: &str, s: Set| {
        inputs[label] =
            json!({"unique_digests":s.len(),"sorted_digest_list_sha256":listing_hash(&s)});
        all.extend(s);
    };
    let zip = Command::new("unzip")
        .arg("-Z1")
        .arg(dir.join("MetroFlow_research_core.zip"))
        .env_remove("ZIPINFO")
        .env_remove("ZIPINFOOPT")
        .output()?;
    if !zip.status.success() {
        return Err("failed to enumerate core ZIP".into());
    }
    add(
        "core_zip",
        read_list(std::str::from_utf8(&zip.stdout)?, true)?,
    );
    for (label, name) in [
        ("adaptive", "adaptive_routing_20261205/members.json"),
        ("presentation", "presentation_audit_20261206/members.json"),
    ] {
        add(label, members(&strict_json::read(&dir.join(name))?)?);
    }
    for (label, name) in [
        ("s3_inputs", "q08_s3_rust_20261212/inputs.sha256"),
        ("s3_runs", "q08_s3_rust_20261212/raw.sha256"),
        ("queue_runs", "q08_queue_research_20261212/runs.sha256"),
    ] {
        add(
            label,
            read_list(&fs::read_to_string(dir.join(name))?, false)?,
        );
    }
    Ok((all, inputs))
}

#[derive(Default)]
struct Counts {
    paths: usize,
    absent: usize,
    required: Set,
    missing: Set,
}
impl Counts {
    fn observe(&mut self, hash: &str, found: bool) {
        self.paths += 1;
        self.required.insert(hash.into());
        if !found {
            self.absent += 1;
            self.missing.insert(hash.into());
        }
    }
    fn report(&self) -> Value {
        json!({"paths_required":self.paths,"paths_listed":self.paths-self.absent,"paths_unlisted":self.absent,
        "unique_required":self.required.len(),"unique_listed":self.required.len()-self.missing.len(),"unique_unlisted":self.missing.len()})
    }
}
fn summarize(consumed: &Value, known: &Set, full: bool) -> R<Value> {
    let mut counts = Counts::default();
    let mut roots = BTreeMap::<&str, Counts>::new();
    for (path, val) in consumed.as_object().ok_or("missing consumed map")? {
        let mut parts = path
            .strip_prefix("/home/")
            .ok_or("unexpected gate prefix")?
            .splitn(3, '/');
        let _ = parts.next();
        let root = parts.next().ok_or("no root")?;
        if !root.starts_with("metroflow_q04_")
            || !root.bytes().all(|x| x.is_ascii_alphanumeric() || x == b'_')
        {
            return Err("invalid Q04 root".into());
        }
        relative(parts.next().ok_or("missing member path")?)?;
        let h = digest(val.as_str().ok_or("invalid consumed file row")?)?;
        let found = known.contains(h);
        counts.observe(h, found);
        roots.entry(root).or_default().observe(h, found);
    }
    if counts.paths == 0 {
        return Err("empty gate inventory".into());
    }
    let by_root: BTreeMap<_, _> = roots.iter().map(|(name, x)| (*name, x.report())).collect();
    let mut report = json!({"scope":"SHA-256 inventory membership only. No payload validation, original path check or attempt census.",
        "raw_verified":false,"total":counts.report(),"by_root":by_root,
        "unlisted_sorted_lf_sha256":listing_hash(&counts.missing),
        "unlisted_sample":counts.missing.iter().take(8).collect::<Vec<_>>()});
    if full {
        report["unlisted_sha256"] = json!(counts.missing);
    }
    Ok(report)
}
fn main() -> R<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if !(args.len() == 1 || args.len() == 2 && args[1] == "--all-digests") {
        return Err("usage: metroflow-q04-inventory-gap BACKUP_DIR [--all-digests]".into());
    }
    let path = Path::new(GATE);
    if file_sha(path)? != PIN {
        return Err("unexpected scientific gate".into());
    }
    let gate = strict_json::read(path)?;
    if file_sha(path)? != PIN {
        return Err("gate changed".into());
    }
    let (known, inputs) = inventory(&Path::new(&args[0]).canonicalize()?)?;
    let mut report = summarize(&gate["consumed_files"], &known, args.len() == 2)?;
    report["schema"] = json!("metroflow_q04_inventory_gap_v1");
    report["gate_sha256"] = json!(PIN);
    report["inputs"] = inputs;
    report["inventory_unique"] = json!(known.len());
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_paths_fail_but_shared_content_is_valid() {
        let h = "a".repeat(64);
        assert!(read_list(&format!("{h}  x\n{h}  x\n"), false).is_err());
        assert!(read_list(&format!("objects/{h}\nobjects/{h}\n"), true).is_err());
        assert_eq!(
            read_list(&format!("{h}  x\n{h}  y\n"), false)
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn sparse_membership_is_deduplicated_across_roots_and_redacted() {
        let a = "a".repeat(64);
        let b = "b".repeat(64);
        let c = json!({"/home/opaque/metroflow_q04_a/one":a,"/home/opaque/metroflow_q04_a/two":b,"/home/opaque/metroflow_q04_b/three":b});
        let r = summarize(&c, &Set::from([a]), true).unwrap();
        assert_eq!(r["total"]["paths_unlisted"], 2);
        assert_eq!(r["total"]["unique_unlisted"], 1);
        assert_eq!(r["by_root"]["metroflow_q04_a"]["paths_listed"], 1);
        assert_eq!(r["unlisted_sha256"], json!([b]));
        assert!(!r.to_string().contains("opaque"));
    }
    #[test]
    fn invalid_inventories_fail_closed() {
        for row in [
            "",
            "xxx  x",
            &format!("{}  ../x", "a".repeat(64)),
            &format!("{}  /x", "a".repeat(64)),
        ] {
            assert!(read_list(row, false).is_err());
        }
        assert!(read_list("objects/aaa", true).is_err());
        assert!(members(&json!({"x":{"bytes":1,"sha256":"bad"}})).is_err());
        assert!(members(&json!({"x":{"sha256":"a".repeat(64)}})).is_err());
    }
}
