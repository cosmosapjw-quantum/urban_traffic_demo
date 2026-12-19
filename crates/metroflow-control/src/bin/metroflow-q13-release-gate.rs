//! Verify the sealed scientific inputs and replay all captured policies offline.
#[allow(dead_code)]
#[path = "metroflow-q13-compare.rs"]
mod compare;
#[allow(dead_code)]
#[path = "metroflow-q13-policy.rs"]
mod policy;
use metroflow_control::{
    file_sha,
    q10_gate::read_strict_json as read,
    q13_gate::{self, A, Q},
    qim_plan, require, Result,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn io<T>(v: std::io::Result<T>) -> Result<T> {
    v.map_err(|e| e.to_string())
}
fn unpack(raw: &Path, id: &str, dst: &Path) -> Result<()> {
    let input = io(fs::File::open(raw.join(format!("{id}.zst"))))?;
    io(zstd::stream::copy_decode(input, io(fs::File::create(dst))?))
}
fn name(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}
fn replay(root: &Path) -> Result<Value> {
    let raw = root.join(A).join("raw");
    let r = root.join(Q).join("C06/1");
    q13_gate::inventory(&raw, &raw.join("SHA256SUMS"))?;
    let tmp = std::env::temp_dir().join(format!(
        "metroflow-q13-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos()
    ));
    io(fs::create_dir(&tmp))?;
    let _scratch = Scratch(tmp.clone());
    for sub in ["witness", "comparisons", "arm"] {
        io(fs::create_dir(tmp.join(sub)))?;
    }
    for side in ["on.json", "off.json"] {
        io(fs::copy(raw.join(side), tmp.join("witness").join(side)))?;
    }
    let manifest = tmp.join("manifest.json");
    let id = io(fs::read_to_string(raw.join("manifest")))?;
    unpack(&raw, id.trim(), &manifest)?;
    require(
        file_sha(&manifest)? == metroflow_control::q10_perf_verify::COARSE_MANIFEST_SHA256,
        "wrong city",
    )?;
    let mut keys = BTreeMap::new();
    for line in io(fs::read_to_string(r.join("keys.tsv")))?.lines() {
        let (label, key) = line.split_once('\t').ok_or("key")?;
        require(
            keys.insert(label.to_string(), key.to_string()).is_none(),
            "duplicate stream",
        )?;
    }
    let mut arms = BTreeMap::new();
    for line in io(fs::read_to_string(raw.join("arms.tsv")))?.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        require(
            fields.len() == 3
                && arms
                    .insert(
                        fields[0].to_owned(),
                        (fields[1].to_owned(), fields[2].to_owned()),
                    )
                    .is_none(),
            "bad arm",
        )?;
    }
    require(arms.len() == 14 && keys.len() == 28, "incomplete campaign")?;
    for set in ["q09", "q10", "fresh"] {
        let fixed = &arms.get(&format!("{set}-fixed")).ok_or("fixed arm")?.0;
        unpack(&raw, fixed, &tmp.join(format!("{set}.csv")))?;
    }
    for (label, (trips, trajectory)) in arms {
        let (set, arm) = label.split_once('-').ok_or("arm label")?;
        let dir = tmp.join("arm");
        unpack(&raw, &trips, &dir.join("trips.csv"))?;
        unpack(&raw, &trajectory, &dir.join("link_traj.json"))?;
        for kind in ["legacy", "candidate"] {
            let key = keys
                .remove(&format!("{label}-{kind}"))
                .ok_or("stream missing")?;
            unpack(&raw, &key, &tmp.join(kind))?;
        }
        if set == "fresh" {
            let day = tmp.join("fresh").join(arm);
            io(fs::create_dir_all(&day))?;
            unpack(&raw, &format!("day-{arm}"), &day.join("day.json"))?;
        }
        let v = compare::evaluate(&[
            name(&manifest),
            name(&dir),
            name(&tmp.join(format!("{set}.csv"))),
            name(&tmp.join("legacy")),
            name(&tmp.join("candidate")),
            name(&tmp.join("q09.csv")),
        ])?;
        require(
            v["trips_sha256"] == trips && v["trajectory_sha256"] == trajectory,
            "input change",
        )?;
        io(fs::write(
            tmp.join("comparisons").join(format!("{label}.json")),
            v.to_string(),
        ))?;
    }
    let v = policy::evaluate(&[
        name(&tmp),
        name(&root.join("results/q10_release_recovery/C06/2/policy.json")),
    ])?;
    require(
        v == read(&r.join("policy.json"))?
            && v["criteria_met"] == true
            && v["fresh_matches_q10"]
                .as_object()
                .is_some_and(|m| m.len() == 5 && m.values().all(|x| x == true)),
        "policy reaggregation mismatch",
    )?;
    Ok(v["fresh"]["comparisons"].clone())
}

fn product(root: &Path) -> Result<()> {
    for grid in ["coarse", "fine"] {
        let v = read(&root.join(format!("{Q}/C08/1/{grid}.json")))?;
        let runs = v["runs"].as_array().ok_or("runs")?;
        require(runs.len() == 7, "missing ABBAAB or CPU confirmation")?;
        for (r, tag) in runs.iter().zip(["0A", "1B", "2B", "3A", "4A", "5B", "6P"]) {
            require(
                r["slot"] == tag
                    && r["states"] == runs[0]["states"]
                    && r["idle_fraction"].as_f64().is_some_and(|x| x >= 0.75)
                    && r["wall_s"].as_f64().is_some_and(|s| s > 0. && s < 600.)
                    && r["rss"].as_u64().is_some_and(|b| b > 0 && b < 4 << 30),
                "resource or state violation",
            )?;
        }
    }
    let r = root.join(Q).join("C09/1");
    let m = read(&r.join("matrix.json"))?;
    let c = &m["cfl_4city_4grid_15pairs"];
    let route = &m["routing_3grid_125_0625_03125"];
    let service = &m["service_2x2_factorial_125_0625"];
    require(
        c["passed_pairs"] == 15
            && c["total_fifo_violations"] == 0
            && c["total_conservation_violations"] == 0
            && c["total_negative_occupancy_cells"] == 0
            && route["grids_s"] == json!([1.25, 0.625, 0.3125])
            && route["all_ledger_63884_conserved"] == true
            && route["all_locked_end_zero"] == true
            && route["all_spillback_refinements_passed"] == true
            && service["transit_passenger_denominator"] == 30020
            && service["failed_mixed_closure_control_preserved"] == true
            && service["dedicated_closure_restart_43200_bit_identical"] == true,
        "integration matrix",
    )?;
    let morph = read(&r.join("loto.json"))?;
    require(
        morph["sweep_50_prod"]["passed"] == 50
            && morph["loto_109x2_town_clustered"]["built_v21"] == 218
            && morph["loto_109x2_town_clustered"]["gate_pass"] == true,
        "morphology",
    )?;
    let v = read(&r.join("combined.json"))?;
    let arm = &v["product_mode_matrix_feeder_2160_100k_86400s"]["combined_dyadic_causal_dedicated"];
    require(
        v["gate_pass"] == true
            && arm["threads_1_vs_8_parity"]["bit_identical"] == true
            && arm["restart_43200s_parity"]["bit_identical"] == true
            && arm["run_1t"]["time_s"] == 86400.
            && arm["transit_completion_pct"]
                .as_f64()
                .is_some_and(|x| x >= 98.5)
            && arm["transit_stranded_pct"]
                .as_f64()
                .is_some_and(|x| x <= 0.5),
        "combined configuration",
    )?;
    for name in ["default_product", "combined_dyadic_causal_dedicated"] {
        let f = &v["spatial_replay_and_python_frontend_audit"][name]["python_stdlib_audit"];
        require(
            f["ledger_frames_verified"] == 95
                && f["unobserved_digest_times_s"] == json!([86400.0])
                && f["viewport_resolutions"].as_object().is_some_and(|m| {
                    m.len() == 3 && m.values().all(|r| r["out_of_bounds_or_truncated"] == 0)
                }),
            "frontend coverage",
        )?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    require(
        (a.len() == 2 || (a.len() == 3 && a[2] == "--require-approved")) && a[0] == "--root",
        "usage: metroflow-q13-release-gate --root DIR [--require-approved]",
    )?;
    let root = Path::new(&a[1]);
    let p = qim_plan::validate_repo(root)?;
    require(p["version"] == "1.5.2", "wrong plan version")?;
    let n = q13_gate::validate(root, &p, a.len() == 3)?;
    product(root)?;
    let comparisons = replay(root)?;
    println!(
        "{}",
        json!({"version":p["version"],"candidate":q13_gate::PIN,"status":p["production_release_status"],"release_accepted":p["release_accepted"],"nodes":n,"paired_rows":14*28613,"comparisons":comparisons})
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_relabelled_slow_trial_even_with_passing_booleans() {
        let tmp =
            std::env::temp_dir().join(format!("q13-crossover-negative-{}", std::process::id()));
        fs::create_dir(&tmp).unwrap();
        let _guard = Scratch(tmp.clone());
        let path = format!("{Q}/C08/1/coarse.json");
        let mut v = read(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(&path),
        )
        .unwrap();
        v["runs"][1]["wall_s"] = json!(920.0);
        v["runs"][1]["fast_limits"] = json!(true);
        v["all_candidate_slots_within_design_limits"] = json!(true);
        let p = tmp.join(path);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, v.to_string()).unwrap();
        assert_eq!(product(&tmp).unwrap_err(), "resource or state violation");
    }
}
