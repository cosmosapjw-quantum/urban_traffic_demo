use serde_json::{json, Value};
use std::{fs, path::PathBuf};
const CASES: [&str; 6] = ["merge", "diverge", "mixed", "reopening", "blocked", "closed"];
const DENS: [u64; 5] = [4, 8, 16, 64, 256];
fn read(p: &str) -> Value { serde_json::from_slice(&fs::read(p).unwrap()).unwrap() }
fn n(v: &Value) -> u64 { v.as_u64().unwrap() }
fn gate_counts(rows: &[&Value], old: bool) -> Value {
    let (cdf_key, raw_key, p95_key) = if old {
        ("old_cdf_pass", "old_raw_pass", "old_p95_pass")
    } else { ("cdf_pass", "raw_pass", "p95_pass") };
    let (mut cdf, mut raw, mut pp, mut pf, mut pu) = (0, 0, 0, 0, 0);
    for row in rows {
        cdf += usize::from(row[cdf_key].as_bool().unwrap());
        raw += usize::from(row[raw_key].as_bool().unwrap());
        match row[p95_key].as_bool() { Some(true) => pp += 1, Some(false) => pf += 1, None => pu += 1 }
    }
    json!({"arms":rows.len(),"cdf_pass":cdf,"raw_rank_pass":raw,
        "p95_pass":pp,"p95_fail":pf,"p95_undefined":pu})
}
fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert_eq!(args.len(), 3);
    let fresh = read(&args[1]);
    let old = read(&args[2]);
    assert_eq!(fresh["schema"], "akm4-e1-affine-refine-v0");
    assert_eq!(old["schema"], "akm4-e1-affine-flow-v0");
    assert_eq!(fresh["max_depth"], 4);
    assert_eq!(fresh["microticks_per_s"], old["microticks_per_s"]);
    assert_eq!(fresh["microticks_per_s"], 1u64 << 24);
    let groups = fresh["groups"].as_array().unwrap();
    let bases = old["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 6);
    assert_eq!(bases.len(), 6);
    let mut rows = Vec::new();
    let (mut quarter, mut steps, mut affine, mut fallback) = (0usize, 0u64, 0u64, 0u64);
    let (mut shortened, mut attempts, mut checks, mut first_samples) = (0u64, 0u64, 0u64, 0u64);
    let (mut max_difference, mut max_fallback_seconds) = (0f64, 0f64);
    let (mut selected_hist, mut attempt_hist) = ([0u64; 5], [0u64; 5]);
    for (index, (group, base)) in groups.iter().zip(bases).enumerate() {
        assert_eq!(group["case"], CASES[index]);
        assert_eq!(group["case"], base["case"]);
        assert_eq!(group["ordered_rk4_reference"], base["ordered_rk4_reference"]);
        let arms = group["arms"].as_array().unwrap();
        let baseline_arms = base["arms"].as_array().unwrap();
        assert_eq!(arms.len(), 5);
        assert_eq!(baseline_arms.len(), 5);
        for (index, (arm, b)) in arms.iter().zip(baseline_arms).enumerate() {
            assert_eq!(arm["status"], "executed", "{}", arm);
            assert_eq!(b["status"], "executed");
            assert_eq!(arm["den"], DENS[index]);
            assert_eq!(arm["den"], b["den"]);
            let receipt = &arm["receipt"];
            let prior = &b["receipt"];
            let v = &arm["against_rk4"];
            let bv = &b["against_rk4"];
            let r = &arm["refinement"];
            for key in ["case", "den", "source", "source_rank", "completed"] {
                assert_eq!(receipt[key], prior[key], "fixture field {key}");
            }
            assert_eq!(receipt["case"], group["case"]);
            assert_eq!(receipt["den"], arm["den"]);
            assert_eq!(receipt["method"], "affine_refined_flow");
            assert_eq!(prior["method"], "affine_flow");
            assert_eq!(v["den"], arm["den"]);
            assert_eq!(bv["den"], b["den"]);
            assert_eq!(v["case"], group["case"]);
            assert_eq!(v["reference_method"], bv["reference_method"]);
            assert_eq!(v["reference_den"], bv["reference_den"]);
            assert_eq!(v["p95_limit_s"], bv["p95_limit_s"]);
            assert_eq!(v["unmatched"], 0);
            let owners = receipt["owners"].as_array().unwrap();
            let prior_owners = prior["owners"].as_array().unwrap();
            assert_eq!(owners.len(), prior_owners.len());
            assert_eq!(owners.len() as u64, n(&receipt["source"]));
            for (owner, prior_owner) in owners.iter().zip(prior_owners) {
                for key in ["id", "lane", "out", "length", "u"] {
                    assert_eq!(owner[key], prior_owner[key], "owner fixture field {key}");
                }
            }
            assert_eq!(r["max_depth"], 4);
            let actual = n(&receipt["work"]["steps"]);
            let bound = 600 * n(&arm["den"]) * 16 + 4 * n(&receipt["source"])
                + u64::from(group["case"] == "reopening") + 1;
            assert_eq!(n(&r["step_bound"]), bound);
            assert_eq!(n(&r["actual_steps"]), actual);
            assert!(actual <= bound);
            assert_eq!(actual, n(&arm["audit"]["affine_steps"]) + n(&arm["audit"]["fallback_steps"]));
            let selected = r["selected_depth_histogram"].as_array().unwrap();
            let builds = r["build_attempts_by_depth"].as_array().unwrap();
            assert_eq!(selected.len(), 5);
            assert_eq!(builds.len(), 5);
            assert_eq!(selected.iter().map(n).sum::<u64>(), actual);
            assert_eq!(builds.iter().map(n).sum::<u64>(), n(&r["build_attempts"]));
            assert!(n(&r["build_attempts"]) <= 5 * actual);
            assert!(n(&r["shortened_steps"]) <= actual);
            assert!(n(&r["fallback_independent_rk4_checks"]) <= n(&arm["audit"]["fallback_steps"]));
            let difference = r["max_fallback_rk4_difference"].as_f64().unwrap();
            let duration = r["fallback_max_duration_s"].as_f64().unwrap();
            assert!(difference.is_finite() && difference >= 0.);
            assert!(duration.is_finite() && duration >= 0.);
            for j in 0..5 { selected_hist[j] += n(&selected[j]); attempt_hist[j] += n(&builds[j]); }
            steps += actual;
            affine += n(&arm["audit"]["affine_steps"]);
            fallback += n(&arm["audit"]["fallback_steps"]);
            shortened += n(&r["shortened_steps"]);
            attempts += n(&r["build_attempts"]);
            checks += n(&r["fallback_independent_rk4_checks"]);
            first_samples += n(&r["fallback_sampled_first_steps"]);
            max_difference = max_difference.max(difference);
            max_fallback_seconds = max_fallback_seconds.max(duration);
            quarter += usize::from(v["common_quarter_rank_flux_pass"].as_bool().unwrap());
            rows.push(json!({
                "case":group["case"],"den":arm["den"],
                "cdf":v["cdf_sup_front_clear_sink"],"cdf_pass":v["cdf_pass"],
                "old_cdf":bv["cdf_sup_front_clear_sink"],"old_cdf_pass":bv["cdf_pass"],
                "raw_rank":v["raw_rank_flux_sup"],"raw_pass":v["raw_rank_flux_pass"],
                "old_raw_rank":bv["raw_rank_flux_sup"],"old_raw_pass":bv["raw_rank_flux_pass"],
                "p95_s":v["matched_p95_s"],"p95_pass":v["p95_pass"],
                "old_p95_s":bv["matched_p95_s"],"old_p95_pass":bv["p95_pass"],
                "p95_limit_s":v["p95_limit_s"],"steps":actual,"old_steps":prior["work"]["steps"],
                "audit":arm["audit"],"refinement":r
            }));
        }
    }
    assert_eq!(rows.len(), 30);
    assert_eq!(steps, affine + fallback);
    let all: Vec<_> = rows.iter().collect();
    let new_totals = gate_counts(&all, false);
    let old_totals = gate_counts(&all, true);
    let per_den: Vec<_> = DENS.iter().map(|&den| {
        let selected: Vec<_> = rows.iter().filter(|r| r["den"] == den).collect();
        json!({"den":den,"new":gate_counts(&selected,false),"old":gate_counts(&selected,true)})
    }).collect();
    let per_case: Vec<_> = CASES.iter().map(|&case| {
        let selected: Vec<_> = rows.iter().filter(|r| r["case"] == case).collect();
        json!({"case":case,"new":gate_counts(&selected,false),"old":gate_counts(&selected,true)})
    }).collect();
    let summary = json!({
        "schema":fresh["schema"],"executed_arms":rows.len(),
        "cdf_pass":new_totals["cdf_pass"],"raw_rank_pass":new_totals["raw_rank_pass"],
        "quarter_diagnostic_pass":quarter,"p95_pass":new_totals["p95_pass"],
        "p95_fail":new_totals["p95_fail"],"p95_undefined":new_totals["p95_undefined"],
        "old_gate_totals":old_totals,"new_gate_totals":new_totals,"per_den":per_den,"per_case":per_case,
        "total_steps":steps,"affine_steps":affine,"fallback_steps":fallback,
        "shortened_steps":shortened,"build_attempts":attempts,
        "selected_depth_histogram":selected_hist,"build_attempts_by_depth":attempt_hist,
        "fallback_independent_rk4_checks":checks,"fallback_sampled_first_steps":first_samples,
        "max_fallback_rk4_difference":max_difference,"fallback_max_duration_s":max_fallback_seconds,
        "same_ordered_rk4_reference":true,"same_fixture_30_arms":true,
        "all_refinement_steps_match_receipts_and_bound":true,"all_unmatched_zero":true,
        "den256":rows.iter().filter(|x|x["den"]==256).collect::<Vec<_>>(),"rows":rows,
        "scope":"original unchanged fixture gates; common quarter only diagnostic; E1 completion not implied"
    });
    let out = PathBuf::from("artifacts/akm4_e1_fallback_native_20261201/C07_SUMMARY.json");
    fs::write(out, serde_json::to_vec_pretty(&summary).unwrap()).unwrap();
    println!("{}", json!({"arms":30,"new":new_totals,"old":old_totals,"quarter_diagnostic":quarter,
        "steps":steps,"affine":affine,"fallback":fallback,"shortened_steps":shortened,
        "build_attempts":attempts,"fallback_checks":checks,"max_fallback_difference":max_difference}));
}
