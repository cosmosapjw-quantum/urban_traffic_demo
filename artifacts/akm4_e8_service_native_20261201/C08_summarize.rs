use serde_json::{json, Value};
use std::fs;
fn median(mut x: Vec<u64>) -> u64 {
    x.sort_unstable();
    x[x.len() / 2]
}
fn main() {
    let root = std::env::args().nth(1).expect("artifact root");
    let suffix = std::env::args().nth(2).unwrap_or_default();
    assert!(suffix.is_empty() || suffix == "REUSE_");
    let output_name = if suffix.is_empty() {
        "C08_PERFORMANCE.json"
    } else {
        "C08_PERFORMANCE_REUSE.json"
    };
    let mut runs = Vec::<Value>::new();
    for n in 1..=3 {
        let text = fs::read_to_string(format!("{root}/C08_SERVICE_{suffix}{n}.log")).unwrap();
        assert!(text.contains("test result: ok. 1 passed; 0 failed;"));
        let marker = "METROFLOW_SERVED_VIEW_KERNEL_BENCH ";
        let line = text
            .lines()
            .find_map(|l| l.split_once(marker).map(|(_, v)| v))
            .unwrap();
        let v: Value = serde_json::from_str(line).unwrap();
        assert_eq!(v["cases"].as_array().unwrap().len(), 13);
        runs.push(v);
    }
    let mut cases = Vec::new();
    for i in 0..13 {
        let first = &runs[0]["cases"][i];
        let mut old = Vec::new();
        let mut cached = Vec::new();
        for r in &runs {
            let c = &r["cases"][i];
            for field in [
                "case",
                "rows",
                "dictionary_values",
                "repeats",
                "deterministic_consumer_digest",
                "fraction_bits",
            ] {
                assert_eq!(c[field], first[field]);
            }
            assert_eq!(c["full_six_field_equality_before_timing"], true);
            assert_eq!(c["per_repeat_consumer_digest_equal"], true);
            old.push(c["original_ns"].as_u64().unwrap());
            cached.push(c["cached_ns"].as_u64().unwrap());
        }
        let om = median(old.clone());
        let cm = median(cached.clone());
        cases.push(json!({"case":first["case"],"rows":first["rows"],"dictionary_values":first["dictionary_values"],
          "repeats_per_process":first["repeats"],"old_ns":old,"cached_ns":cached,
          "median_old_ns":om,"median_cached_ns":cm,"ratio_of_medians":om as f64/cm as f64,
          "same_digest_across_processes":true,"provenance":first["provenance"]}));
    }
    let k: Value = serde_json::from_str(
        &fs::read_to_string(format!("{root}/C08_k06_runs/summary.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(k["processes"], 25);
    assert_eq!(k["semantic_matches"], 25);
    assert_eq!(k["native_byte_matches"], 20);
    let baseline = k["modes"][0]["median_wall_ns"].as_u64().unwrap();
    let modes: Vec<_> = k["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| {
            let mut v = m.clone();
            v["python_over_mode_median"] =
                json!(baseline as f64 / m["median_wall_ns"].as_u64().unwrap() as f64);
            v
        })
        .collect();
    let result = json!({"service":{"fresh_processes":3,"cases":cases,
      "scope":runs[0]["scope"],"construction_timed":true,"scratch_reused_across_services":!suffix.is_empty(),"scratch_payload_bytes":4096,"workspace_charge":16384,
      "city_throughput_measured":false},"k06":{"fresh_processes":25,"semantic_matches":25,"native_byte_matches":20,"modes":modes,
      "scope":k["scope"],"timing":k["timing"]}});
    let output = serde_json::to_string_pretty(&result).unwrap();
    fs::write(format!("{root}/{output_name}"), format!("{output}\n")).unwrap();
    println!("{output}");
}
