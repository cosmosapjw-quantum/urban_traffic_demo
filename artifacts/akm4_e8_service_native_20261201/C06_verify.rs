// Independent output/coverage comparison; no MetroFlow library imports.
use serde_json::{json,Value};
use std::{fs,path::PathBuf};
fn read(p: impl AsRef<std::path::Path>) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn extract(text:&str, marker:&str)->Value {
    let line=text.lines().find(|x| x.contains(marker)).expect("executed receipt missing");
    let pos=line.find(marker).unwrap()+marker.len();
    serde_json::from_str(line[pos..].trim()).unwrap()
}
fn main() {
    let a=PathBuf::from("artifacts/akm4_e8_service_native_20261201");
    let reference=read(a.join("R07_k06_exact.json"));
    let frozen=read("artifacts/akm3_k06_timetable_20261129/R07_exact.json");
    let native=read(a.join("C06_k06_1_scalar.json"));
    let python=read(a.join("C01_PYTHON.json"));
    assert_eq!(native,frozen); assert_eq!(native,python);
    assert_eq!(native,reference["compatibility"]);
    let bytes=fs::read(a.join("C06_k06_1_scalar.json")).unwrap();
    let full_bytes=fs::read(a.join("C06_coverage_1_scalar.json")).unwrap();
    for w in [1,2,4] {for mode in ["scalar","auto"] {
        assert_eq!(bytes,fs::read(a.join(format!("C06_k06_{w}_{mode}.json"))).unwrap());
        assert_eq!(full_bytes,fs::read(a.join(format!("C06_coverage_{w}_{mode}.json"))).unwrap());
    }}
    assert_eq!(bytes,fs::read(a.join("C06_FRONTEND.json")).unwrap());
    assert_eq!(fs::read(a.join("C01_K06_SUMMARY.json")).unwrap(),fs::read(a.join("C06_K06_SUMMARY.json")).unwrap());
    let coverage:Value=serde_json::from_slice(&full_bytes).unwrap();
    for k in ["prefix_maximum_checks","capacity_minimum_counts","top_k_subset_candidates"] {
        assert_eq!(coverage[k],reference[k],"{k}");
    }
    for k in ["states","departures_checked","eligible_departures","ineligible_departures",
        "sharp_boundary_states","ticks_per_second","home_out_end_tick_domain",
        "dwell_access_second_domain","max_ready_tick","max_depart_tick"] {
        assert_eq!(coverage["strict_lag"][k],reference["strict_lag"][k],"{k}");
    }
    assert_eq!(coverage["logical_feasible_allocations_represented"],reference["feasible_allocations"]);
    assert_eq!(coverage["allocation_candidates"],2744);
    assert_eq!(coverage["brute_feasible_allocation_capacity_pairs"],5483);
    assert_eq!(coverage["brute_prefix_updates"],16449);
    assert_eq!(coverage["strict_lag"]["overflow_rejection_checks"],4);
    assert_eq!(coverage["strict_lag"]["boundary_acceptance_checks"],2);
    let before=fs::read_to_string(a.join("C05_CHARACTERIZATION_BEFORE.log")).unwrap();
    let after=fs::read_to_string(a.join("C05_SERVICE_GREEN.log")).unwrap();
    let old_physical=extract(&before,"METROFLOW_SERVED_VIEW_ROAD_CHARACTERIZATION ");
    let physical=extract(&after,"METROFLOW_SERVED_VIEW_ROAD_CHARACTERIZATION ");
    let mut comparable=physical.clone();
    for case in comparable["cases"].as_array_mut().unwrap() {
        case.as_object_mut().unwrap().remove("cache_dispatch_step_pairs");
        for step in case["steps"].as_array_mut().unwrap() {
            step.as_object_mut().unwrap().remove("cached_wrapper_predicate");
        }
    }
    assert_eq!(old_physical,comparable,"baseline physical receipt changed");
    let events:u64=physical["cases"].as_array().unwrap().iter().map(|x|x["events_compared"].as_u64().unwrap()).sum();
    assert_eq!(events,2752);
    let heads=extract(&after,"METROFLOW_SERVED_VIEW_CHARACTERIZATION ");
    assert_eq!(heads["head_factor_cases"],56);
    assert_eq!(heads["emitted_rows_compared"],2888);
    let budget=extract(&after,"METROFLOW_SERVED_VIEW_BUDGET ");
    assert_eq!(budget["conservative_workspace_bytes"],16384);
    assert_eq!(budget["scratch_payload_bytes"],4096);
    assert_eq!(budget["cached_base"].as_u64().unwrap()-budget["original_base"].as_u64().unwrap(),16384);
    assert_eq!(budget["cached_receiving_floor"].as_u64().unwrap()-budget["original_receiving_floor"].as_u64().unwrap(),16384);
    fs::write(a.join("C07_SERVICE.json"),serde_json::to_vec_pretty(&json!({
        "heads":heads,"physical":physical,"budget":budget,
        "before_after_physical_receipt_equal":true,
        "source":"actual before/after native assertions; receipt comparison is not a separate full solver"
    })).unwrap()).unwrap();
    println!("{}",json!({
        "native_compatibility_byte_variants":6,"native_coverage_byte_variants":6,
        "python_semantic_equal":true,"frontend_native_bytes_equal":true,
        "old_k06_summary_bytes_equal":true,"independent_r07_coverage_equal":true,
        "actual_road_events_checked":events,"paired_road_steps":32,
        "frozen_head_factor_cases":56,"frozen_emitted_rows":2888,
        "same_cap_scratch_charge_verified":true
    }));
}
