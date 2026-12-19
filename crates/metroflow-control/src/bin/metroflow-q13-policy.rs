//! Join independently replayed arm summaries. Require strict separation for
//! the uncontrolled comparison and check the weaker cost-only witness too.
use metroflow_control::q10_theory::{compare_policy_intervals, PolicyDominanceVerdict};
use metroflow_control::{read_json, require, Result};
use serde_json::{json, Value};
use std::path::Path;

fn bounds(summary: &Value) -> Result<(f64, f64)> {
    let lo = summary["lower_s"].as_f64().ok_or("missing lower")?;
    let hi = if summary["unbounded"] == true {
        require(
            summary.get("upper_s") == Some(&Value::Null)
                && summary["censored"].as_u64().is_some_and(|x| x > 0),
            "missing unbounded evidence",
        )?;
        f64::INFINITY
    } else {
        require(
            summary["unbounded"] == false && summary["censored"] == 0,
            "missing censor evidence",
        )?;
        summary["upper_s"].as_f64().ok_or("missing upper")?
    };
    require(0. <= lo && lo <= hi, "invalid bounds")?;
    Ok((lo, hi))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    println!("{}", evaluate(&args)?);
    Ok(())
}

pub fn evaluate(args: &[String]) -> Result<Value> {
    require(
        args.len() == 2,
        "usage: metroflow-q13-policy WORK_DIR Q10_POLICY",
    )?;
    let root = Path::new(&args[0]);
    let old = read_json(Path::new(&args[1]))?;
    let mut report = json!({});
    let on = "spillback_enroute_on";
    let off = "spillback_enroute_off";
    let control = "uncontrolled_q08_enroute_on";
    let mut accepted = true;
    for set in ["q09", "q10", "fresh"] {
        let mut arms = json!({});
        for arm in ["fixed", on, off, control, "uncontrolled_q08_enroute_off"] {
            if set == "q09" && arm == "uncontrolled_q08_enroute_off" {
                continue;
            }
            let v = read_json(&root.join(format!("comparisons/{set}-{arm}.json")))?;
            require(
                v["all"]["n"] == 28613 && v["peak"]["n"] == 8433,
                "sample size",
            )?;
            if set != "fresh" {
                let prev = if arm == "uncontrolled_q08_enroute_off" {
                    &old["branch_active_enroute_control_cases"]
                        ["flagship_uncontrolled_enroute_isolation"]["enroute_off"]
                } else {
                    &old[if set == "q09" {
                        "frozen_q09_re_evaluation"
                    } else {
                        "fresh_q10_c04_engine_evaluation"
                    }]["arms"][arm]
                };
                require(
                    v["trips_sha256"] == prev["trips_csv_sha256"]
                        && v["trajectory_sha256"] == prev["link_traj_sha256"],
                    &format!("historical input mismatch {set} {arm}"),
                )?;
            }
            require(v["od_changes_from_fixed"] == json!([]), "arm OD drift")?;
            if set == "fresh" {
                let day = read_json(&root.join(format!("fresh/{arm}/day.json")))?;
                require(
                    day["time_s"] == 86400.
                        && day["route_choice"]["counters"]["enroute_switches"]
                            == v["outward_enroute_switches"],
                    "day counter mismatch",
                )?;
                report["fresh_matches_q10"][arm] = json!(v == report["q10"]["arms"][arm]);
            }
            arms[arm] = v;
        }
        let same = ["trips_sha256", "trajectory_sha256"]
            .iter()
            .all(|&k| arms[on][k] == arms[off][k]);
        if set != "q09" {
            let inactive = &arms["uncontrolled_q08_enroute_off"];
            accepted &= inactive["outward_enroute_switches"] == 0
                && arms[control]["outward_enroute_switches"]
                    .as_u64()
                    .is_some_and(|x| x > 0)
                && arms[control]["trips_sha256"] != inactive["trips_sha256"];
        }
        let mut comparisons = json!({});
        for sample in ["all", "peak"] {
            for (a, b) in [(on, "fixed"), (off, "fixed"), (on, control)] {
                let imp = bounds(&arms[a][sample])?;
                let ctrl = bounds(&arms[b][sample])?;
                let verdict = compare_policy_intervals(imp, ctrl);
                let structural = bounds(&arms[a][format!("realized_{sample}")])?.1 < ctrl.0;
                if b == control {
                    accepted &= structural && verdict == PolicyDominanceVerdict::ProvenReduction;
                }
                comparisons[sample][format!("{a}_vs_{b}")] =
                    json!({"verdict":verdict,"cost_only_separation":structural});
            }
        }
        report[set] = json!({"arms":arms,"comparisons":comparisons,"same_on_off_realization":same});
    }
    let a = read_json(&root.join("witness/off.json"))?;
    let b = read_json(&root.join("witness/on.json"))?;
    let switches = |x: &Value| {
        x["route_choice"]["counters"]["enroute_switches"]
            .as_u64()
            .ok_or("missing switches")
    };
    let cost = |x: &Value| {
        x["car_travel_time_s"]["road_offer_to_exit"]["mean"]
            .as_f64()
            .ok_or("missing road cost")
    };
    accepted &= switches(&a)? == 0 && switches(&b)? > 0 && cost(&b)? < cost(&a)?;
    report["witness"] = json!({"off":[switches(&a)?,cost(&a)?],"on":[switches(&b)?,cost(&b)?]});
    report["criteria_met"] = json!(accepted);
    require(accepted, "policy requirement failed")?;
    Ok(report)
}
