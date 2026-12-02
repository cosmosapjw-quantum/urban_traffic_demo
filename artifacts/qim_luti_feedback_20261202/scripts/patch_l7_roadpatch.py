#!/usr/bin/env python3
"""L7 patch: a declared static road patch carried through every LUTI epoch (bottleneck, bypass)."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

L = "qim_luti.rs"
sub(L, '''    /// Rule C: half width of the tie band in standard errors.
    pub tie_z: f64,
}''', '''    /// Rule C: half width of the tie band in standard errors.
    pub tie_z: f64,
    /// Static road patch carried through every epoch: (unpatched base manifest, patched manifest)
    /// of the frozen city; the static keys that differ between them are replaced in each epoch's
    /// manifest after checking that the epoch holds the unpatched values (roads do not grow).
    #[serde(default)]
    pub road_patch: Option<(String, String)>,
}

/// Apply the declared static road patch to a prepared manifest (new static identity).
pub fn apply_road_patch(manifest: &mut Value, patch: &Option<(String, String)>) -> CoreResult<Value> {
    let Some((base_p, patched_p)) = patch else { return Ok(Value::Null) };
    let read = |p: &str| -> CoreResult<Value> { serde_json::from_slice(&std::fs::read(p).map_err(|e| bad(format!("{p}: {e}")))?).map_err(je) };
    let (base, patched) = (read(base_p)?, read(patched_p)?);
    let (bs, ps) = (base["static"].as_object().ok_or_else(|| bad("road patch base static"))?, patched["static"].as_object().ok_or_else(|| bad("road patch static"))?);
    let skip = ["identity", "city_identity", "schedule_identity"];
    let keys: Vec<String> = ps.keys().filter(|k| !skip.contains(&k.as_str()) && bs.get(*k) != ps.get(*k)).cloned().collect();
    if keys.is_empty() || bs.keys().any(|k| !ps.contains_key(k)) {
        return Err(bad("road patch: no static difference, or keys removed"));
    }
    let st = manifest["static"].as_object_mut().ok_or_else(|| bad("manifest static"))?;
    for k in &keys {
        if st.get(k) != bs.get(k) {
            return Err(bad(format!("road patch: the epoch's static {k} differs from the unpatched base")));
        }
        st.insert(k.clone(), ps[k].clone());
    }
    st.insert("identity".into(), json!(""));
    let id = frozen_city::hash(&serde_json::to_vec(&manifest["static"]).map_err(je)?);
    manifest["static"]["identity"] = json!(id);
    Ok(json!({"patched_keys": keys, "base_static_identity": base["static"]["identity"], "patched_static_identity": patched["static"]["identity"], "static_identity": id}))
}''')
sub(L, '''    let (snapshot, city) = crate::qim_mm_prepare::native_snapshot(root, case, matrix)?;
    let (manifest, _) = crate::v1_prepare_city::prepare(root, case, matrix, STEP_S)?;''', '''    let (snapshot, city) = crate::qim_mm_prepare::native_snapshot(root, case, matrix)?;
    let (mut manifest, _) = crate::v1_prepare_city::prepare(root, case, matrix, STEP_S)?;
    apply_road_patch(&mut manifest, &config.road_patch)?;''')
sub(L, '''    let (manifest, report) = crate::v1_prepare_city::prepare_snapshot(snap.clone(), case, matrix, STEP_S)?;''', '''    let (mut manifest, report) = crate::v1_prepare_city::prepare_snapshot(snap.clone(), case, matrix, STEP_S)?;
    let road_patch = apply_road_patch(&mut manifest, &state.config.road_patch)?;''')
sub(L, '''        "population_after": population,''', '''        "road_patch": road_patch, "population_after": population,''')
sub(L, '''            config: Config { case: "c".into(), adapter: "full".into(), rule: rule.into(), increment: 100, service: "none".into(), bridge_urban: false, tie_z: 1. },''',
    '''            config: Config { case: "c".into(), adapter: "full".into(), rule: rule.into(), increment: 100, service: "none".into(), bridge_urban: false, tie_z: 1., road_patch: None },''')
print("patched l7")
