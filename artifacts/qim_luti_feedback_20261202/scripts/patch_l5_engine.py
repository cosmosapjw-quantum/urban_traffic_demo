#!/usr/bin/env python3
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/v1_qim_engine.rs"
t = p.read_text()
old = '''pub fn run_qim_native(manifest: serde_json::Value, end_s: f64, digest_at: &[f64], law: &str) -> CoreResult<serde_json::Value> {
    let mut cfg = QimRunConfig::parse(law)?;
    let mm_input = cfg.load_mm(&manifest)?;
    let mm_manifest = mm_input.as_ref().map(|_| manifest.clone());
'''
new = old + '''    let binding = serde_json::json!({"manifest_static_identity": manifest["static"]["identity"],
        "city_identity": manifest["calendar"]["city_identity"], "model_identity": cfg.identity(), "run_spec": cfg.canonical()});
'''
assert t.count(old) == 1, t.count(old)
t = t.replace(old, new)
old2 = '''            let out = serde_json::json!({"snapshots": q.mm.as_ref().map(|m| m.access_rows.clone()), "realized": realized,'''
new2 = '''            let mut binding = binding.clone();
            binding["end_s"] = serde_json::json!(q.road_state.t);
            let out = serde_json::json!({"binding": binding, "full": q.mm_full_access(), "snapshots": q.mm.as_ref().map(|m| m.access_rows.clone()), "realized": realized,'''
assert t.count(old2) == 1, t.count(old2)
t = t.replace(old2, new2)
p.write_text(t)
print("engine patched")
