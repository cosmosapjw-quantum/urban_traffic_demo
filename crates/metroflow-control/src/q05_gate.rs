//! Q05 presentation integration admission; keeps the historical numerical contract.
use crate::{file_sha, require, Result};
use serde_json::{json, Value};
use std::path::{Component, Path, PathBuf};

type R<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[path = "../../metroflow-rust/src/bin/qim_adaptive_growth/strict_json.rs"]
mod strict_json;

const PRIOR_PATH: &str = "artifacts/q05_integration_20261205/PLAN_1_3.json";
const PRIOR_SHA: &str = "04a16989966b0f736a42d308666d4e2237a386868fbca7c3042724aecfe6e04f";
const COMPONENTS: [&str; 5] = ["native", "projection", "browser", "media", "package"];

fn read(path: &Path) -> Result<Value> {
    strict_json::read(path).map_err(|e| format!("{}: {e}", path.display()))
}
fn relative(root: &Path, name: &str) -> Result<PathBuf> {
    require(
        !name.is_empty()
            && Path::new(name)
                .components()
                .all(|c| matches!(c, Component::Normal(_))),
        "Q05 evidence path must be repository-relative normal components",
    )?;
    let p = root.join(name);
    require(
        p.canonicalize()
            .map_err(|e| e.to_string())?
            .starts_with(root.canonicalize().map_err(|e| e.to_string())?),
        "Q05 evidence path escapes repository",
    )?;
    Ok(p)
}
fn bound(root: &Path, binding: &Value) -> Result<Value> {
    let name = binding["path"]
        .as_str()
        .ok_or("Q05 evidence path missing")?;
    let digest = binding["sha256"]
        .as_str()
        .ok_or("Q05 evidence SHA-256 missing")?;
    require(
        digest.len() == 64
            && digest
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "Q05 evidence SHA-256 malformed",
    )?;
    let p = relative(root, name)?;
    require(
        file_sha(&p)? == digest,
        &format!("Q05 evidence hash mismatch: {name}"),
    )?;
    let v = read(&p)?;
    require(
        file_sha(&p)? == digest,
        &format!("Q05 evidence changed while reading: {name}"),
    )?;
    Ok(v)
}
fn promotion(old: &Value, p: &Value) -> Result<()> {
    let mut expected = old.clone();
    expected["version"] = json!("1.4.0");
    expected["nodes"][4]["status"] = json!("VERIFIED_SCOPED");
    for key in [
        "q05_prior_plan",
        "q05_prior_plan_sha256",
        "q05_evidence",
        "q05_evidence_sha256",
    ] {
        expected[key] = p[key].clone();
    }
    require(
        expected == *p,
        "Q05 promotion changed historical contract or unrelated node",
    )
}
fn projection(v: &Value) -> Result<()> {
    require(
        v["schema"] == "metroflow_q05_review_comparison_v1"
            && v["status"] == "VERIFIED_MATCHED_PAIR"
            && v["calendar_exactly_equal"] == true
            && v["base_city_exactly_equal"] == true,
        "Q05 matched native comparison missing",
    )?;
    for name in ["baseline", "detour"] {
        let s = &v["arms"][name];
        require(
            s["schema"] == "metroflow_q05_review_summary_v1"
                && s["resource_limits_met"] == true
                && s["frame_count"].as_u64() == Some(288)
                && s["horizon_s"].as_f64() == Some(86400.)
                && s["link_frame_checks"].as_u64().is_some_and(|n| n > 0)
                && s["max_abs_link_balance_residual_atoms"].as_f64() == Some(0.)
                && s["max_abs_link_interval_residual_atoms"].as_f64() == Some(0.),
            &format!("Q05 projection obligations failed for {name}"),
        )?;
    }
    Ok(())
}
fn browser(v: &Value) -> Result<()> {
    require(
        v["schema"] == "metroflow_q05_review_browser_v1"
            && v["status"] == "VERIFIED_NATIVE_PRESENTATION"
            && v["frames"].as_u64() == Some(288)
            && v["runtime_exceptions"].as_u64() == Some(0)
            && v["play_pause_verified"] == true
            && v["reverse_direction_native_values_verified"] == true
            && v["keyboard_verified"] == true,
        "Q05 browser interaction or exception check failed",
    )?;
    let checks = v["checks"]
        .as_array()
        .ok_or("Q05 browser frame checks missing")?;
    require(checks.len() == 288, "Q05 browser frame coverage")?;
    for (i, c) in checks.iter().enumerate() {
        require(
            c["frame"].as_u64() == Some(i as u64)
                && c["time_s"].as_f64() == Some((i + 1) as f64 * 300.)
                && c["selected_link_and_native_density_exact"] == true,
            "Q05 browser frame or native value mismatch",
        )?;
    }
    Ok(())
}
fn components(root: &Path, gate: &Value) -> Result<()> {
    require(
        gate["schema"] == "metroflow_q05_integration_v1"
            && gate["status"] == "VERIFIED_SCOPED"
            && gate["scope"] == "Q05_integrated_native_review"
            && gate["release_accepted"] == false,
        "Q05 integration evidence scope or status",
    )?;
    let c = gate["components"]
        .as_object()
        .ok_or("Q05 components missing")?;
    require(
        c.len() == COMPONENTS.len() && COMPONENTS.iter().all(|name| c.contains_key(*name)),
        "Q05 exact component inventory",
    )?;
    for name in COMPONENTS {
        let binding = &c[name];
        require(
            binding.as_object().is_some_and(|b| {
                b.len() == 2 && b.contains_key("path") && b.contains_key("sha256")
            }),
            "Q05 component binding must contain path and sha256",
        )?;
        let v = bound(root, binding)?;
        match name {
            "native" => require(
                v["status"] == "VERIFIED"
                    && v["same_input_canonical_parity"] == true
                    && v["arms"].as_u64() == Some(2)
                    && v["restart_parity"] == true,
                "Q05 native parity or restart evidence missing",
            )?,
            "projection" => projection(&v)?,
            "browser" => browser(&v)?,
            "media" => require(
                v["status"] == "VERIFIED"
                    && v["duration_s"].as_f64() == Some(72.)
                    && v["frames"].as_u64() == Some(1728)
                    && v["width"].as_u64() == Some(1600)
                    && v["height"].as_u64() == Some(1000)
                    && v["decoder_exit"].as_i64() == Some(0),
                "Q05 media decode or dimensions failed",
            )?,
            "package" => require(
                v["status"] == "VERIFIED"
                    && v["zip_test_exit"].as_i64() == Some(0)
                    && v["manifest_hashes_verified"] == true,
                "Q05 package integrity failed",
            )?,
            _ => unreachable!(),
        }
    }
    Ok(())
}

pub(super) fn validate(root: &Path, p: &Value) -> Result<()> {
    validate_inner(root, p, true)
}

/// Validate all committed repository-internal Q05 and prior Q04/Q03 bindings without
/// requiring the external host-local Q04 raw archive directory.
pub(super) fn validate_repo_only(root: &Path, p: &Value) -> Result<()> {
    validate_inner(root, p, false)
}

fn validate_inner(root: &Path, p: &Value, check_external_q04_raw: bool) -> Result<()> {
    require(
        read(&root.join(super::AUTHORITY))? == *p,
        "Q05 parsed plan disagreement",
    )?;
    require(
        p["q05_prior_plan"] == PRIOR_PATH && p["q05_prior_plan_sha256"] == PRIOR_SHA,
        "Q05 exact prior plan binding",
    )?;
    let old = bound(root, &json!({"path":PRIOR_PATH,"sha256":PRIOR_SHA}))?;
    require(
        old["version"] == "1.3.0" && old["nodes"][4]["status"] == "PLANNED",
        "Q05 prior integration stage",
    )?;
    if check_external_q04_raw {
        super::q04_gate::validate_retained(root, &old)?;
    } else {
        super::q04_gate::validate_retained_repo_only(root, &old)?;
    }
    promotion(&old, p)?;
    let gate = bound(
        root,
        &json!({"path":p["q05_evidence"],"sha256":p["q05_evidence_sha256"]}),
    )?;
    components(root, &gate)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    struct Fixture {
        root: PathBuf,
        gate: Value,
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    fn write(root: &Path, name: &str, value: &Value) -> Value {
        let file = format!("{name}.json");
        fs::write(root.join(&file), serde_json::to_vec(value).unwrap()).unwrap();
        json!({"path":file,"sha256":file_sha(&root.join(file)).unwrap()})
    }
    fn fixture() -> Fixture {
        let root = std::env::temp_dir().join(format!(
            "metroflow-q05-gate-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let arm = json!({"schema":"metroflow_q05_review_summary_v1","resource_limits_met":true,
            "frame_count":288,"horizon_s":86400.,"link_frame_checks":288,
            "max_abs_link_balance_residual_atoms":0,"max_abs_link_interval_residual_atoms":0});
        let reports = [
            (
                "native",
                json!({"status":"VERIFIED","same_input_canonical_parity":true,"arms":2,"restart_parity":true}),
            ),
            (
                "projection",
                json!({"schema":"metroflow_q05_review_comparison_v1","status":"VERIFIED_MATCHED_PAIR",
                "calendar_exactly_equal":true,"base_city_exactly_equal":true,"arms":{"baseline":arm,"detour":arm}}),
            ),
            (
                "browser",
                json!({"schema":"metroflow_q05_review_browser_v1","status":"VERIFIED_NATIVE_PRESENTATION",
                "frames":288,"runtime_exceptions":0,"play_pause_verified":true,
                "reverse_direction_native_values_verified":true,"keyboard_verified":true,
                "checks":(0..288).map(|i|json!({"frame":i,"time_s":(i+1)*300,
                    "selected_link_and_native_density_exact":true})).collect::<Vec<_>>()}),
            ),
            (
                "media",
                json!({"status":"VERIFIED","duration_s":72.,"frames":1728,"width":1600,"height":1000,"decoder_exit":0}),
            ),
            (
                "package",
                json!({"status":"VERIFIED","zip_test_exit":0,"manifest_hashes_verified":true}),
            ),
        ];
        let mut gate = json!({"schema":"metroflow_q05_integration_v1","status":"VERIFIED_SCOPED",
            "scope":"Q05_integrated_native_review","release_accepted":false,"components":{}});
        for (name, report) in reports {
            gate["components"][name] = write(&root, name, &report);
        }
        Fixture { root, gate }
    }
    #[test]
    fn missing_native_parity_and_failed_component_are_rejected() {
        let mut f = fixture();
        components(&f.root, &f.gate).unwrap();
        let mut native = read(&f.root.join("native.json")).unwrap();
        native
            .as_object_mut()
            .unwrap()
            .remove("same_input_canonical_parity");
        f.gate["components"]["native"] = write(&f.root, "native", &native);
        assert!(components(&f.root, &f.gate)
            .unwrap_err()
            .contains("native parity"));
        native["same_input_canonical_parity"] = json!(true);
        f.gate["components"]["native"] = write(&f.root, "native", &native);
        let mut media = read(&f.root.join("media.json")).unwrap();
        media["decoder_exit"] = json!(1);
        f.gate["components"]["media"] = write(&f.root, "media", &media);
        assert!(components(&f.root, &f.gate)
            .unwrap_err()
            .contains("media decode"));
    }
    #[test]
    fn component_hash_binding_and_browser_coverage_are_checked() {
        let mut f = fixture();
        fs::write(f.root.join("package.json"), b"{}").unwrap();
        assert!(components(&f.root, &f.gate)
            .unwrap_err()
            .contains("hash mismatch"));
        f.gate["components"]["package"] = write(
            &f.root,
            "package",
            &json!({"status":"VERIFIED","zip_test_exit":0,"manifest_hashes_verified":true}),
        );
        let mut b = read(&f.root.join("browser.json")).unwrap();
        b["checks"][200]["frame"] = json!(199);
        f.gate["components"]["browser"] = write(&f.root, "browser", &b);
        assert!(components(&f.root, &f.gate)
            .unwrap_err()
            .contains("frame or native value"));
        assert!(relative(&f.root, "../package.json").is_err());
    }
    #[test]
    fn promotion_preserves_numerical_contract_and_release_boundary() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let old = bound(&root, &json!({"path":PRIOR_PATH,"sha256":PRIOR_SHA})).unwrap();
        let mut p = old.clone();
        p["version"] = json!("1.4.0");
        p["nodes"][4]["status"] = json!("VERIFIED_SCOPED");
        for key in [
            "q05_prior_plan",
            "q05_prior_plan_sha256",
            "q05_evidence",
            "q05_evidence_sha256",
        ] {
            p[key] = Value::Null;
        }
        promotion(&old, &p).unwrap();
        for (pointer, value) in [
            ("/wall_s", json!(7201)),
            (
                "/refinement/case_horizon_overrides/coastal_weekend_s41/horizon_s",
                json!(28800),
            ),
            ("/acceptance_status", json!("VERIFIED_SCOPED")),
            ("/release_accepted", json!(true)),
            ("/nodes/3/status", json!("PLANNED")),
        ] {
            let mut bad = p.clone();
            *bad.pointer_mut(pointer).unwrap() = value;
            assert!(promotion(&old, &bad).is_err(), "{pointer}");
        }
        let f = fixture();
        let mut released = f.gate.clone();
        released["release_accepted"] = json!(true);
        assert!(components(&f.root, &released).is_err());
    }
}
