//! Post-run inventory, common-arm comparisons and sensitivity to right censoring.
use metroflow_control::{file_sha, qim_plan, read_json, require, Result};
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs, path::Path};
const GROUPS: [(&str, usize, usize); 15] = [
    ("grid", 23, 7),
    ("feeder", 8, 4),
    ("probe", 8, 2),
    ("resolved", 4, 4),
    ("confirm", 1, 0),
    ("connected", 2, 2),
    ("departure", 1, 1),
    ("fast", 1, 1),
    ("fast-departure", 1, 1),
    ("gain300", 1, 1),
    ("gain900", 1, 1),
    ("gain1800", 1, 1),
    ("fine-standard", 2, 2),
    ("fine-fast", 1, 1),
    ("fine-gain300", 1, 1),
];
fn scan(root: &Path, dir: &Path, inventory: &mut BTreeMap<String, Value>) -> Result<()> {
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let e = entry.map_err(|e| e.to_string())?;
        let path = e.path();
        let ty = e.file_type().map_err(|e| e.to_string())?;
        if ty.is_dir() {
            scan(root, &path, inventory)?;
            continue;
        }
        let name = e.file_name().into_string().map_err(|_| "bad path")?;
        let Some(base) = name.strip_suffix(".execution.json") else {
            continue;
        };
        let launch = read_json(&path)?;
        if launch["bin"] != "metroflow-qim-run" {
            continue;
        }
        let output = dir.join(format!("{base}.json"));
        let r = read_json(&output)?;
        let wall = launch["wall_s"].as_f64().ok_or("wall")?;
        let rss = 1024.
            * launch["rusage_user_system_maxrss_kib"][2]
                .as_f64()
                .ok_or("rss")?;
        let t = launch["args"][2]
            .as_str()
            .ok_or("duration")?
            .parse::<u64>()
            .map_err(|e| e.to_string())?;
        let step = r["step_s"].as_f64().ok_or("dt")?;
        let key = path
            .strip_prefix(root)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .to_string();
        require(
            launch["exit_code"] == 0
                && launch["threads"] == 1
                && launch["address_space_bytes"] == qim_plan::BYTES
                && wall > 0.
                && wall <= qim_plan::WALL_S as f64
                && rss > 0.
                && rss <= qim_plan::BYTES as f64
                && r["time_s"].as_f64() == Some(t as f64)
                && r["steps"].as_f64().map(|n| n * step) == Some(t as f64)
                && r["python_runtime_dependency"] == "none"
                && r["executable_sha256"] == launch["sha256"]
                && launch["sha256"].as_str().is_some_and(|s| s.len() == 64)
                && r["schema"] == "metroflow_qim_receipt_v1",
            &format!("receipt mismatch {key}"),
        )?;
        inventory.insert(key,json!({"duration_s":t,"step_s":step,"wall_s":wall,"rss_bytes":rss as u64,"launch_sha256":file_sha(&path)?,"receipt_sha256":file_sha(&output)?,"binary_sha256":launch["sha256"]}));
    }
    Ok(())
}
fn tie(delta: f64, missing: u64, n: u64, static_missing: u64) -> Option<f64> {
    (static_missing == 0 && delta < 0. && missing > 0).then(|| -delta * n as f64 / missing as f64)
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    require(
        args.len() == 2,
        "usage: metroflow-campaign-summary RAW_ROOT PAIR_REPORTS",
    )?;
    let root = Path::new(&args[0]);
    let reports = Path::new(&args[1]);
    let mut inventory = BTreeMap::new();
    let mut full = 0;
    for (group, n, days) in GROUPS {
        let before = inventory.len();
        scan(root, &root.join(group), &mut inventory)?;
        let observed = inventory
            .iter()
            .filter(|(k, v)| Path::new(k).starts_with(group) && v["duration_s"] == 86400)
            .count();
        require(
            inventory.len() == before + n && observed == days,
            &format!("incomplete group {group}"),
        )?;
        full += observed;
    }
    let mut contrasts = BTreeMap::new();
    let mut costs = BTreeMap::new();
    for &(group, _, _) in &GROUPS[5..] {
        let stem = if group == "connected" {
            "connected_pair"
        } else {
            group
        };
        let variant = if group == "connected" {
            "standard"
        } else {
            group
        };
        let variant = variant.strip_prefix("fine-").unwrap_or(variant);
        let static_key = if group.starts_with("fine-") {
            "fine-standard/static.execution.json"
        } else {
            "connected/static.execution.json"
        };
        let report = read_json(&reports.join(format!("{stem}.json")))?;
        let row = &report["all"];
        let a = &report["arms"]["dynamic"];
        let key = format!("{group}/dynamic.execution.json");
        require(
            report["site"] == "s65-197"
                && report["policy_variant"] == variant
                && row["static_censored"].as_u64().and_then(|m| {
                    report["arms"]["static"]["outward_completed_only"]["count"]
                        .as_u64()
                        .map(|n| n.checked_add(m) == Some(28613))
                }) == Some(true)
                && row["n"] == 28613
                && report["arms"]["static"]["receipt_sha256"]
                    == inventory[static_key]["receipt_sha256"]
                && a["receipt_sha256"] == inventory[&key]["receipt_sha256"]
                && a["execution_sha256"] == inventory[&key]["launch_sha256"],
            "mismatched arm",
        )?;
        let delta = row["dynamic_minus_static_s"].as_f64().ok_or("contrast")?;
        let censored = row["dynamic_censored"].as_u64().ok_or("censor count")?;
        let fixed_missing = row["static_censored"]
            .as_u64()
            .ok_or("static censor count")?;
        require(
            censored <= 28613
                && a["outward_completed_only"]["count"].as_u64() == Some(28613 - censored),
            "inconsistent censor count",
        )?;
        let bound = tie(delta, censored, 28613, fixed_missing);
        costs.insert(group, delta);
        contrasts.insert(group,json!({"delta_s":delta,"static_unfinished_outward":fixed_missing,"unfinished_outward":censored,"mean_additional_s_per_unfinished_to_tie_static":bound,"outward_completed_only_mean_s":a["outward_completed_only"]["mean"],"all_road_and_pending_empty":a["pending"]==0&&a["on_road"]==0,"transit_completed":a["transit_completed"]}));
    }
    let on = costs["fast"] - costs["connected"];
    let off = costs["fast-departure"] - costs["departure"];
    // Same closure. The common denominator is the fixed-policy full-day demand.
    // The three conditional means can hide missing journeys, so retain the
    // joint horizon costs and counts separately in each pair report.
    let mut checks = BTreeMap::new();
    for (label, lo, hi) in [
        ("static", "connected/static", "fine-standard/static"),
        ("standard", "connected/dynamic", "fine-standard/dynamic"),
        ("fast", "fast/dynamic", "fine-fast/dynamic"),
        ("gain300", "gain300/dynamic", "fine-gain300/dynamic"),
    ] {
        let c = read_json(&root.join(format!("{lo}.json")))?;
        let f = read_json(&root.join(format!("{hi}.json")))?;
        require(
            c["step_s"] == 1.25
                && f["step_s"] == 0.625
                && c["integerization"] == f["integerization"]
                && c["executable_sha256"] == f["executable_sha256"]
                && c["route_choice"]["spec"] == f["route_choice"]["spec"],
            "refinement mismatch",
        )?;
        if label == "static" {
            require(
                c["vehicles"]["trips_created"] == 63884,
                "unexpected fixed demand",
            )?;
        }
        let mut comparison = metroflow_control::qim_acceptance::refinement(&c, &f, 63884., 24)?;
        let series = comparison["curve"]["cumulative_sinks"]
            .as_array()
            .ok_or("curve")?;
        let differences: Vec<f64> = (0..24)
            .map(|i| {
                Ok(series[1][i].as_f64().ok_or("fine count")?
                    - series[0][i].as_f64().ok_or("coarse count")?)
            })
            .collect::<Result<_>>()?;
        comparison["first_hour_end_above_2pct"] = json!(differences
            .iter()
            .position(|x| x.abs() > 0.02 * 63884.)
            .map(|i| i + 1));
        comparison["hourly_cumulative_fine_minus_coarse"] = json!(differences);
        checks.insert(label, comparison);
    }

    let result = json!({"schema":"metroflow_q08_native_inventory_v1","solver_runs":inventory.len(),"full_days":full,"executions":inventory,"connected":contrasts,"closure_refinements_fixed_denominator":checks,
    "contrast_10_minus_60_s":{"enroute_on":on,"enroute_off":off,"difference_on_minus_off":on-off},
    "scope":"Realized horizons, not trip completion counts. Post-run hashes. A positive tie threshold assumes the static arm finishes and only unfinished dynamic outward cars incur extra time beyond midnight and no change to the realized prefix. Null for censored static or no positive finite tie. No assumption about actual clearance."});
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    #[test]
    fn residual_cost_threshold() {
        assert_eq!(super::tie(-10., 5, 100, 3), None);
        assert_eq!(super::tie(-10., 5, 100, 0), Some(200.));
        assert_eq!(super::tie(-10., 0, 100, 0), None);
        assert_eq!(super::tie(10., 5, 100, 0), None);
    }
}
