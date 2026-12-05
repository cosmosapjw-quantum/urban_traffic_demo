//! Prepare the four A11 road-step refinements from the archived Q05 city pair.
//! Usage: metroflow-adaptive-refine-input SOURCE_ROOT NEW_OUTPUT_ROOT
//! SOURCE_ROOT/{baseline,detour}/{manifest,mm}.json must be the exact Q05 bytes.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn Error>>;

// artifacts/q05_integration_20261205/native_validation.json ("consumed_files")
const ARMS: [(&str, &str, &str, usize); 2] = [
    (
        "baseline",
        "944470572852ab1847728ffbf6bec9f74cd88d5d95c33e21d6ad28e509b3465b",
        "94b76941b66514fa972d01fd042a2f5704593b9717291c2346fe6ddc38a20e56",
        1586,
    ),
    (
        "detour",
        "c2d64c14cbdf31109c7e550ba9b2cd68e1b2585077d20acceb1abe8234295306",
        "1c7d544e9b7afe6638a1172b1cea759b0cbe6f1ae95b3e62a09b09bce88f48d2",
        1587,
    ),
];
fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn value_sha(v: &Value) -> Result<String> {
    Ok(sha(&serde_json::to_vec(v)?))
}
fn read_frozen(path: &Path, expected: &str) -> Result<Value> {
    let bytes = fs::read(path)?;
    if sha(&bytes) != expected {
        return Err(format!("Q05 source byte identity mismatch: {}", path.display()).into());
    }
    Ok(serde_json::from_slice(&bytes)?)
}
// Same serialization and blank-key convention as qim_adaptive_growth::seal.
fn seal(v: &mut Value, field: &str) -> Result<String> {
    if !v[field].is_string() {
        return Err(format!("missing identity: {field}").into());
    }
    v[field] = json!("");
    let id = value_sha(v)?;
    v[field] = json!(id);
    Ok(id)
}
fn verify_id(v: &Value, key: &str) -> Result<()> {
    if v[key] != seal(&mut v.clone(), key)? {
        return Err(format!("invalid identity: {key}").into());
    }
    Ok(())
}
fn verify_binding(m: &Value, mm: &Value) -> Result<()> {
    verify_id(&m["calendar"], "schedule_identity")?;
    verify_id(&m["static"], "identity")?;
    verify_id(mm, "identity")?;
    if m["calendar"]["schedule_identity"] != m["static"]["schedule_identity"]
        || m["calendar"]["city_identity"] != m["static"]["city_identity"]
        || m["static"]["city_identity"] != mm["city_identity"]
        || m["static"]["identity"] != mm["manifest_static_identity"]
    {
        return Err("cross-file native identity mismatch".into());
    }
    Ok(())
}
fn make_grid(m0: &Value, x0: &Value, dt: f64) -> Result<(Value, Value)> {
    if m0["static"]["step_s"].as_f64() != Some(5.) || ![2.5, 1.25].contains(&dt) {
        return Err("A11 requires fixed 5 s source and a registered refinement".into());
    }
    let (mut m, mut x) = (m0.clone(), x0.clone());
    m["static"]["step_s"] = json!(dt);
    x["manifest_static_identity"] = json!(seal(&mut m["static"], "identity")?);
    seal(&mut x, "identity")?;
    verify_binding(&m, &x)?;
    // Invert exactly the four declared edits. Compare every other value, including the complete
    // calendar, physical groups, route arcs, windows, activities, capacity and all sidecar data.
    let (mut back, mut side) = (m.clone(), x.clone());
    for k in ["identity", "step_s"] {
        back["static"][k] = m0["static"][k].clone();
    }
    for k in ["identity", "manifest_static_identity"] {
        side[k] = x0[k].clone();
    }
    if &back != m0 || &side != x0 {
        return Err("refinement changed input outside the authorized fields".into());
    }
    Ok((m, x))
}
fn stage(src: &Path, out: &Path) -> Result<()> {
    let mut rows = Vec::new();
    let mut common_calendar = None;
    for (arm, hm, hx, n) in ARMS {
        let m = read_frozen(&src.join(arm).join("manifest.json"), hm)?;
        let x = read_frozen(&src.join(arm).join("mm.json"), hx)?;
        verify_binding(&m, &x)?;
        if m["static"]["link_ids"].as_array().map(Vec::len) != Some(n) {
            return Err("link count mismatch".into());
        }
        if common_calendar
            .as_ref()
            .is_some_and(|c| c != &m["calendar"])
        {
            return Err("Q05 arms have unequal calendars".into());
        }
        common_calendar = Some(m["calendar"].clone());
        for dt in [2.5, 1.25] {
            let (manifest, mm) = make_grid(&m, &x, dt)?;
            let rel = format!("{arm}/dt{dt}");
            let p = out.join(&rel);
            fs::create_dir_all(&p)?;
            let mb = serde_json::to_vec(&manifest)?;
            let xb = serde_json::to_vec(&mm)?;
            fs::write(p.join("manifest.json"), &mb)?;
            fs::write(p.join("mm.json"), &xb)?;
            let m_disk = read_frozen(&p.join("manifest.json"), &sha(&mb))?;
            let x_disk = read_frozen(&p.join("mm.json"), &sha(&xb))?;
            verify_binding(&m_disk, &x_disk)?;
            rows.push(json!({"input_directory":rel,"arm":arm,"dt_s":dt,"links":n,
                "frozen_manifest_sha256":hm,"frozen_mm_sha256":hx,
                "manifest_sha256":sha(&mb),"mm_sha256":sha(&xb),
                "calendar_sha256":value_sha(&manifest["calendar"])?,
                "schedule_identity":manifest["calendar"]["schedule_identity"],
                "links_sha256":value_sha(&manifest["static"]["link_ids"])?,
                "static_identity":manifest["static"]["identity"],"mm_identity":mm["identity"]}));
        }
    }
    fs::write(
        out.join("refinement_inputs.json"),
        serde_json::to_vec_pretty(
            &json!({"scope":"A11 matched-input preparation only","changes":["manifest.static.step_s","manifest.static.identity","mm.manifest_static_identity","mm.identity"],"calendar_equal_across_arms":true,"rows":rows}),
        )?,
    )?;
    Ok(())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: metroflow-adaptive-refine-input SOURCE_ROOT NEW_OUTPUT_ROOT".into());
    }
    let (src, out) = (Path::new(&args[0]), Path::new(&args[1]));
    // Exclusive ownership of the new output directory. A partial write remains unaccepted
    // until the final receipt exists; failed preparation cleans only this invocation's new dir.
    fs::create_dir(out)?;
    if let Err(e) = stage(src, out) {
        fs::remove_dir_all(out)?;
        return Err(e);
    }
    Ok(())
}
