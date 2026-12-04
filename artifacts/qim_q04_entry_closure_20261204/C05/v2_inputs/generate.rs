use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    error::Error,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

type R<T> = Result<T, Box<dyn Error>>;
const BASE: (&str, &str) = (
    "/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests/valley_weekday_s7.dt5.json",
    "adf06da234307ab75f83733aea18f05643b7beda20b17213c9015b5df4ff854c",
);
const INPUTS: [(&str, &str, &str); 2] = [
    ("H0", "/home/cosmosapjw/metroflow_qim_followup_raw_20261202/manifests/valley_weekday_s7.bottleneck_thru10.dt5.json",
     "373327e481fb2193c767f1fd237bcfcc6fc7fb86a34406c3925c46fcd0fe863e"),
    ("H1", "/home/cosmosapjw/metroflow_qim_routing_raw_20261202/manifests/valley_weekday_s7.bottleneck_thru10_crossing2.dt5.json",
     "320a5ff433e3b11345ab212c469c4c7a0e2f8f445eb59f1fcb5f4451d5d96514"),
];
const CROSSING: &str = "b:g9:20>g9:22|0";
const LAW: &str = "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors;routing=dynamic;route_update=60;route_rel=0.15;route_abs=60;route_max=2;route_gap=300;enroute=off";
const LIB: &str = "/home/cosmosapjw/metroflow_q04_native_economy_target_20261204/release/deps/lib_metroflow_rust.rlib";
const LIB_SHA: &str = "954f4ec4a48ff60536686542a1b188c7350726950558eed83aebbce102074d7e";
fn need(b: bool, s: &str) -> R<()> {
    if b {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn file_hash(p: impl AsRef<Path>) -> R<String> {
    Ok(hash(&fs::read(p)?))
}
fn read_pinned(p: &str, expected: &str) -> R<Value> {
    let b = fs::read(p)?;
    need(
        hash(&b) == expected,
        &format!("original bytes changed: {p}"),
    )?;
    Ok(serde_json::from_slice(&b)?)
}
// Identical to native adaptive_growth::seal and qim_luti::apply_road_patch.
fn seal(v: &mut Value) -> R<String> {
    need(v.is_object(), "static object")?;
    v["identity"] = json!("");
    let h = hash(&serde_json::to_vec(v)?);
    v["identity"] = json!(h);
    Ok(h)
}
fn escaped(s: &str) -> String {
    s.replace('~', "~0").replace('/', "~1")
}
fn changed(a: Option<&Value>, b: Option<&Value>, path: &str, out: &mut Vec<Value>) {
    match (a, b) {
        (Some(Value::Object(a)), Some(Value::Object(b))) => {
            let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
            for k in keys {
                changed(a.get(k), b.get(k), &format!("{path}/{}", escaped(k)), out);
            }
        }
        (Some(Value::Array(a)), Some(Value::Array(b))) => {
            for i in 0..a.len().max(b.len()) {
                changed(a.get(i), b.get(i), &format!("{path}/{i}"), out);
            }
        }
        _ => {
            // Serialized scalar equality retains number representation and signed zero.
            let equal = match (a, b) {
                (Some(a), Some(b)) => {
                    serde_json::to_vec(a).unwrap() == serde_json::to_vec(b).unwrap()
                }
                (None, None) => true,
                _ => false,
            };
            if !equal {
                out.push(
                    json!({"path":path,"before_present":a.is_some(),"after_present":b.is_some(),
                    "before":a,"after":b}),
                );
            }
        }
    }
}
fn diffs(a: &Value, b: &Value) -> Vec<Value> {
    let mut out = Vec::new();
    changed(Some(a), Some(b), "", &mut out);
    out
}
fn without_identity(v: &Value) -> Value {
    let mut s = v["static"].clone();
    s.as_object_mut().unwrap().remove("identity");
    s
}
fn write_new(p: &Path, value: &Value, pretty: bool) -> R<String> {
    let mut bytes = if pretty {
        serde_json::to_vec_pretty(value)?
    } else {
        serde_json::to_vec(value)?
    };
    bytes.push(b'\n');
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(p)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    need(
        serde_json::to_vec(&serde_json::from_slice::<Value>(&fs::read(p)?)?)?
            == serde_json::to_vec(value)?,
        "native binary64 roundtrip changed a field",
    )?;
    Ok(hash(&bytes))
}
fn main() -> R<()> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("output directory argument required")?,
    );
    need(dir.is_dir(), "output directory must already exist")?;
    for name in [
        "road_h0.json",
        "road_h1.json",
        "geometry_contrast.json",
        "delta.json",
    ] {
        need(
            !dir.join(name).exists(),
            "refuse to overwrite existing generated artifacts",
        )?;
    }
    need(
        file_hash(LIB)? == LIB_SHA,
        "native library changed since source inspection",
    )?;
    let base = read_pinned(BASE.0, BASE.1)?;
    let old: Vec<Value> = INPUTS
        .iter()
        .map(|(_, p, h)| read_pinned(p, h))
        .collect::<R<_>>()?;
    let mut new = old.clone();
    let expected_window = json!([[44, 21600.0, 36000.0, 0.1]]);
    let changed_paths = vec!["/static/identity", "/static/windows/0/2"];
    let mut records = Vec::new();
    for i in 0..2 {
        need(
            serde_json::to_vec(&old[i]["static"]["windows"])?
                == serde_json::to_vec(&expected_window)?,
            "original window is not the authorized common window",
        )?;
        let links = old[i]["static"]["link_ids"]
            .as_array()
            .ok_or("link_ids array")?;
        need(links.len() == 1586 + i, "original link count")?;
        need(
            if i == 0 {
                !links.iter().any(|v| v == CROSSING)
            } else {
                links[1586] == CROSSING
            },
            "original crossing contrast",
        )?;
        let mut check = old[i]["static"].clone();
        let old_native_seal = seal(&mut check)?;
        new[i]["static"]["windows"][0][2] = json!(86400.0);
        let new_identity = seal(&mut new[i]["static"])?;
        let delta = diffs(&old[i], &new[i]);
        let paths: Vec<&str> = delta.iter().map(|v| v["path"].as_str().unwrap()).collect();
        need(paths == changed_paths, "unexpected semantic changed path")?;
        let mut reversed = new[i].clone();
        reversed["static"]["windows"][0][2] = old[i]["static"]["windows"][0][2].clone();
        reversed["static"]["identity"] = old[i]["static"]["identity"].clone();
        need(
            serde_json::to_vec(&reversed)? == serde_json::to_vec(&old[i])?,
            "more than authorized end/identity fields changed",
        )?;
        let file = dir.join(format!("road_h{i}.json"));
        let new_sha = write_new(&file, &new[i], false)?;
        let patch = Some((
            BASE.0.to_owned(),
            file.to_str().ok_or("UTF8 path")?.to_owned(),
        ));
        let mut applied = base.clone();
        let patch_report = _metroflow_rust::qim_luti::apply_road_patch(&mut applied, &patch)
            .map_err(|e| e.to_string())?;
        need(
            serde_json::to_vec(&applied["static"])? == serde_json::to_vec(&new[i]["static"])?,
            "existing native apply_road_patch did not reproduce new static object",
        )?;
        let binding = json!({
            "status":"deferred_until_campaign_sidecar_is_prepared",
            "reason":"transfers=live requires the actual resealed MM input; this generator owns road manifests only",
            "requested_law_without_future_mm":LAW,
            "static_patch_validation":"existing native qim_luti::apply_road_patch reproduced every new static field exactly"
        });
        records.push(json!({
            "label":INPUTS[i].0,
            "original_path":INPUTS[i].1,"original_sha256":INPUTS[i].2,
            "original_static_identity":old[i]["static"]["identity"],
            "original_static_native_reseal_identity":old_native_seal,
            "original_declared_identity_matches_native_reseal":old[i]["static"]["identity"] == old_native_seal,
            "new_path":file,"new_sha256":new_sha,"new_static_identity":new_identity,
            "changed_json_paths":paths,"delta":delta,
            "all_other_fields_exact_native_semantic_equality":true,
            "native_roundtrip_exact":true,"link_count":links.len(),
            "native_apply_road_patch":patch_report,"native_typed_spec_binding":binding
        }));
    }
    let old_contrast = diffs(&without_identity(&old[0]), &without_identity(&old[1]));
    let new_contrast = diffs(&without_identity(&new[0]), &without_identity(&new[1]));
    need(
        serde_json::to_vec(&old_contrast)? == serde_json::to_vec(&new_contrast)?,
        "H0 to H1 geometric contrast changed",
    )?;
    need(
        !old_contrast.is_empty(),
        "original geometric contrast is empty",
    )?;
    let contrast_sha = write_new(
        &dir.join("geometry_contrast.json"),
        &json!({
            "scope":"static fields excluding derived identity; paths relative to static",
            "original_h0_to_h1":old_contrast,"new_h0_to_h1":new_contrast,
            "exact_equal":true
        }),
        true,
    )?;
    for (_, p, h) in INPUTS {
        need(file_hash(p)? == h, "original mutated during generation")?;
    }
    need(
        file_hash(BASE.0)? == BASE.1,
        "base mutated during generation",
    )?;
    need(
        file_hash(LIB)? == LIB_SHA,
        "native library changed during generation",
    )?;
    let source = dir.join("generate.rs");
    let executable = std::env::current_exe()?;
    let report = json!({
        "schema":"metroflow-q04-prospective-witness-window-end-v2",
        "preparation_only":true,"physical_runs_executed":0,
        "scope":"END-ONLY common bottleneck extension; no amplitude, geometry, calendar or response change",
        "authorized_window_before":[44,21600.0,36000.0,0.1],
        "authorized_window_after":[44,21600.0,86400.0,0.1],
        "seal_algorithm":"set static.identity to empty string; sha256(serde_json::to_vec(static)); set identity to hex digest",
        "generator_source":source,"generator_source_sha256":file_hash(&source)?,
        "generator_executable":executable,"generator_executable_sha256":file_hash(&executable)?,
        "native_library":LIB,"native_library_sha256":LIB_SHA,
        "base_path":BASE.0,"base_sha256":BASE.1,
        "manifests":records,
        "geometry_contrast":{
            "original_and_new_exact_equal":true,"crossing_link":CROSSING,
            "h0_link_count":1586,"h1_link_count":1587,
            "path_count":old_contrast.len(),
            "artifact":dir.join("geometry_contrast.json"),"artifact_sha256":contrast_sha,
            "delta_sha256":hash(&serde_json::to_vec(&old_contrast)?)
        },
        "gates":{"original_hashes_valid":true,"originals_preserved":true,
            "exactly_one_window_end_plus_derived_identity":true,
            "calendar_and_all_other_fields_preserved":true,
            "common_change_identical_in_h0_and_h1":true,
            "original_geometric_contrast_preserved":true,
            "existing_native_apply_road_patch_matches":true,
            "native_static_patch_binding_valid":true},
        "complete_preparation_pass":true
    });
    let delta_sha = write_new(&dir.join("delta.json"), &report, true)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "complete_preparation_pass":true,
            "h0_sha256":report["manifests"][0]["new_sha256"],
            "h1_sha256":report["manifests"][1]["new_sha256"],
            "delta_sha256":delta_sha,
            "geometric_contrast_paths":old_contrast.len(),
            "original_native_identity_matches":[
                report["manifests"][0]["original_declared_identity_matches_native_reseal"],
                report["manifests"][1]["original_declared_identity_matches_native_reseal"]
            ]
        }))?
    );
    Ok(())
}
