//! Compare fixed-route, full-day event-clock experiments against the frozen Q08 pair.
//! Run from the repository root with two anchors/ directories. The old pair is
//! pinned by the committed summary hashes and the new one by its run receipts.
use metroflow_control::{file_sha, qim_acceptance::refinement, read_json, require, sha, Result};
use serde_json::{json, Value};
use std::path::Path;
const REFERENCE: &str =
    include_str!("../../../../results/q08_queue_research_20261212/comparison.json");
const LIMIT: u64 = 8 << 30;
const QUEUE: &str = "METROFLOW_QIM_QUEUE_CERT";

fn n(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64().ok_or_else(|| format!("invalid {k}"))
}
fn real(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64()
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("invalid {k}"))
}
fn count(v: &Value, k: &str, size: usize) -> Result<()> {
    require(
        v[k].as_array().is_some_and(|a| a.len() == size),
        &format!("expected {size} entries in {k}"),
    )
}

// Walk the two documents together so a failed comparison points to the first
// changed physical observable. Numeric equality alone loses the sign of zero.
fn exact(a: &Value, b: &Value, path: &str) -> Result<()> {
    match (a, b) {
        (Value::Object(l), Value::Object(r)) => {
            for (k, v) in l {
                let p = format!("{path}/{k}");
                exact(v, r.get(k).ok_or_else(|| format!("{p}: missing"))?, &p)?;
            }
            if let Some(k) = r.keys().find(|k| !l.contains_key(*k)) {
                return Err(format!("{path}/{k}: unexpected"));
            }
        }
        (Value::Array(l), Value::Array(r)) => {
            require(l.len() == r.len(), &format!("{path}: different lengths"))?;
            for (i, (x, y)) in l.iter().zip(r).enumerate() {
                exact(x, y, &format!("{path}/{i}"))?;
            }
        }
        _ if a == b && a.as_f64().map(f64::to_bits) == b.as_f64().map(f64::to_bits) => (),
        _ => return Err(format!("{path}: mismatch")),
    }
    Ok(())
}
fn strip_day(d: &mut Value) {
    if let Some(m) = d.as_object_mut() {
        for k in [
            "wall_s",
            "peak_rss_bytes",
            "timing_s",
            "preview_workspace",
            "executable_sha256",
            "event_work",
        ] {
            m.remove(k);
        }
    }
    if let Some(m) = d["clock_event_audit"].as_object_mut() {
        m.remove("scope");
    }
    if let Some(a) = d["hourly"].as_array_mut() {
        for h in a {
            if let Some(m) = h.as_object_mut() {
                m.remove("wall_s");
            }
        }
    }
}

use metroflow_control::event_work::work;
fn observed(e: &Value, fast: bool) -> Result<()> {
    let vars = e["observation_env"].as_array().ok_or("observation_env")?;
    let locks = vars
        .iter()
        .filter(|v| {
            v[0] == QUEUE
                && v[1]
                    .as_str()
                    .is_some_and(|s| s.ends_with("/day.locks.json"))
                && v.as_array().is_some_and(|a| a.len() == 2)
        })
        .count();
    let enabled = vars.contains(&json!(["METROFLOW_QIM_EVENT_FAST", "1"]));
    require(
        locks == 1 && enabled == fast && vars.len() == 1 + usize::from(fast),
        "unexpected observation or fast flag",
    )
}
fn digest(v: &Value) -> bool {
    v.as_str()
        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}
fn launch(e: &Value, d: &Value, i: &Value, s: &Value, fast: bool) -> Result<()> {
    observed(e, fast)?;
    let args = &e["args"];
    count(e, "args", 6)?;
    let (spec, mm) = args[5]
        .as_str()
        .and_then(|v| v.split_once(";mm="))
        .ok_or("policy")?;
    require(
        e["exit_code"] == 0
            && e.get("launch_error") == Some(&Value::Null)
            && e["bin"] == "metroflow-qim-run"
            && e["threads"] == 1
            && e["choice_observers"] == false
            && digest(&e["sha256"])
            && e["sha256"] == d["executable_sha256"]
            && e["observed_file_sha256"][QUEUE] == s["locks_sha256"],
        "execution metadata",
    )?;
    require(
        *args == i["argv"]
            && args[0] == "--threads=1"
            && args[2] == "86400"
            && args[1]
                .as_str()
                .is_some_and(|v| v.ends_with("/closure0.manifest.sparse.json"))
            && args[3].as_str().is_some_and(|v| v.ends_with("/day.json"))
            && args[4] == "28800,43200,64800,86400",
        "day arguments",
    )?;
    const POLICY: &str =
        "kinematic-wave;admit=offer;wait_clock=offer;transfers=live;source=causal;clock=anchors";
    require(
        spec == POLICY && mm.ends_with("/closure0.mm.json") && digest(&i["mm_sha256"]),
        "launch contract",
    )
}
struct Run {
    day: Value,
    locks: Value,
    inputs: Value,
    metrics: Value,
}
fn control(pinned: &Value, run: &Value, fresh: bool) -> Result<()> {
    if fresh {
        for k in ["group", "step_s", "state_sha256", "reference_digest_match"] {
            exact(&pinned[k], run.get(k).ok_or("missing control identity")?, k)?;
        }
        Ok(())
    } else {
        exact(pinned, run, "published receipt")
    }
}
#[test]
fn fresh_control_may_change_wall_but_not_state() {
    let r: Value = serde_json::from_str(REFERENCE).unwrap();
    let p = &r["anchors"]["fine"]["receipt"];
    let mut d = p.clone();
    d["wall_s"] = json!(11.);
    assert!(control(p, &d, false).is_err());
    control(p, &d, true).unwrap();
    d["state_sha256"][0] = json!("0".repeat(64));
    assert!(control(p, &d, true).is_err());
}
fn load(dir: &Path, step: f64, reference: Option<&Value>, fresh: bool) -> Result<Run> {
    let s = read_json(&dir.join("summary.json"))?;
    if let Some(pinned) = reference {
        control(pinned, &s, fresh)?;
    }
    for (key, file) in [
        ("receipt_sha256", "day.json"),
        ("launch_sha256", "day.execution.json"),
        ("locks_sha256", "day.locks.json"),
    ] {
        require(
            file_sha(&dir.join(file))? == s[key],
            &format!("{file} digest"),
        )?;
    }
    let mut d = read_json(&dir.join("day.json"))?;
    let mut l = read_json(&dir.join("day.locks.json"))?;
    let mut i = read_json(&dir.join("inputs.json"))?;
    let e = read_json(&dir.join("day.execution.json"))?;
    launch(&e, &d, &i, &s, reference.is_none())?;
    let (manifest, mm) = if step == 1.25 {
        (
            "844fa3b71d2347240312e8d1db6bd01b2ecbdb9548dfb082cbbcc68bd2928b4e",
            "089424e4f66ab3e85a1d237666cce7b269513d426e3f65902b7e500c477e07ff",
        )
    } else {
        (
            "918a0b0a79b10ad6be58c7b26b5259615fc2c314e44f5e39de30c0eadfc2b0bf",
            "ce2c4efe291cbff828fb8c2508511b04d8b7efe8377b1d07f1285905b83f7d01",
        )
    };
    require(
        i["manifest_sha256"] == manifest && i["mm_sha256"] == mm,
        "unfrozen grid inputs",
    )?;
    require(
        s["group"] == "anchors"
            && i["group"] == "anchors"
            && i["step_s"] == step
            && s["step_s"] == step
            && d["time_s"] == 86400.
            && d["step_s"] == step
            && d["threads"] == 1
            && d["python_runtime_dependency"] == "none"
            && d["manifest_sha256"] == i["manifest_sha256"]
            && d["run_spec"] == l["binding"]["run_spec"]
            && d["model_identity"] == l["binding"]["model_identity"]
            && d["vehicles"]["trips_created"] == 63884,
        "simulation binding",
    )?;
    // Input paths vary between archive and replay. Preserve the fingerprints,
    // previous-day references and the policy check above.
    i.as_object_mut().ok_or("inputs")?.remove("argv");
    let wall = real(&e, "wall_s")?;
    let rss = n(&d, "peak_rss_bytes")?;
    count(&e, "rusage_user_system_maxrss_kib", 3)?;
    let usage = &e["rusage_user_system_maxrss_kib"];
    require(
        s["wall_s"] == e["wall_s"]
            && wall > 0.
            && wall <= 7200.
            && real(&d, "wall_s")? > 0.
            && n(&e, "address_space_bytes")? == LIMIT
            && rss > 0
            && rss <= LIMIT
            && usage[2]
                .as_f64()
                .is_some_and(|k| k > 0. && k * 1024. <= LIMIT as f64)
            && usage[0].as_f64().is_some_and(|x| x > 0.)
            && usage[1].as_f64().is_some_and(|x| x >= 0.)
            && real(&d["timing_s"], "simulation")? > 0.,
        "execution resources",
    )?;
    count(&d, "hourly", 24)?;
    for h in d["hourly"].as_array().ok_or("hourly")? {
        real(h, "wall_s")?;
    }
    count(&d, "state_digests", 4)?;
    count(&l, "samples", 288)?;
    count(&l, "digests", 4)?;
    require(
        l["sample_s"] == 300 && l["digests"] == s["state_sha256"],
        "queue or checkpoint binding",
    )?;
    for (j, t) in [28800., 43200., 64800., 86400.].into_iter().enumerate() {
        let h = &d["state_digests"][j];
        require(
            h["time_s"] == t && h["sha256"] == l["digests"][j] && digest(&h["sha256"]),
            &format!("state {t}"),
        )?;
    }
    for (j, sample) in l["samples"].as_array().ok_or("samples")?.iter().enumerate() {
        require(
            real(sample, "t")? == ((j + 1) * 300) as f64,
            &format!("sample {j}"),
        )?;
    }
    let metrics = json!({"receipt":s,"inputs_sha256":file_sha(&dir.join("inputs.json"))?,"executable_sha256":d["executable_sha256"],"work":work(&d,reference.is_none())?,
        "preview_workspace":d["preview_workspace"],"peak_rss_bytes":rss,"rusage_user_system_maxrss_kib":usage,
        "wall_s":wall,"timing_s":d["timing_s"],"queue_audit_s":l["audit_s"]});
    for k in ["audit_s", "scan_s", "graph_s"] {
        real(&l, k)?;
        l.as_object_mut().ok_or("locks")?.remove(k);
    }
    strip_day(&mut d);
    Ok(Run {
        day: d,
        locks: l,
        inputs: i,
        metrics,
    })
}
fn compare(old: &Run, new: &Run) -> Result<Value> {
    exact(&old.inputs, &new.inputs, "inputs")?;
    exact(&old.locks, &new.locks, "locks")?;
    exact(&old.day, &new.day, "day")?;
    let normalized_hash = |v: &Value| {
        serde_json::to_vec(v)
            .map(|b| sha(&b))
            .map_err(|e| e.to_string())
    };
    let t0 = real(&old.metrics, "wall_s")?;
    let t1 = real(&new.metrics, "wall_s")?;
    Ok(
        json!({"baseline":old.metrics,"fast":new.metrics,"wall_ratio_baseline_over_fast":t0/t1,
        "normalized_day_sha256":normalized_hash(&new.day)?,"normalized_locks_sha256":normalized_hash(&new.locks)?,
        "physical_report_equal":true,"queue_samples_equal":288,"state_digests_equal":4,
        "manifest_sha256":new.inputs["manifest_sha256"],"mm_sha256":new.inputs["mm_sha256"],
        "transit":new.day["multimodal"]["by_mode"]["transit"],
        "completed_by_mode":new.day["vehicles"]["completed"],"locked_end":new.locks["locked_end"]}),
    )
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let fresh = args.len() == 3 && args[2] == "--fresh-control";
    require(
        args.len() == 2 || fresh,
        "usage: metroflow-event-compare OLD_ANCHORS NEW_ANCHORS [--fresh-control]",
    )?;
    let published: Value = serde_json::from_str(REFERENCE).map_err(|e| e.to_string())?;
    let anchors = &published["anchors"];
    let pair = |path: &Path, pin: bool| -> Result<[Run; 2]> {
        let grid = |name: &str, dt: f64| {
            load(
                &path.join(name),
                dt,
                pin.then_some(&anchors[name]["receipt"]),
                fresh,
            )
            .map_err(|e| format!("{}/{name}: {e}", path.display()))
        };
        Ok([grid("coarse", 1.25)?, grid("fine", 0.625)?])
    };
    let old = pair(Path::new(&args[0]), true)?;
    let r0 = refinement(&old[0].day, &old[1].day, 63884., 24)?;
    exact(&anchors["refinement"], &r0, "published refinement")?;
    let new = pair(Path::new(&args[1]), false)?;
    if fresh {
        require(
            old[0].metrics["executable_sha256"] == new[0].metrics["executable_sha256"],
            "fresh binary mismatch",
        )?;
    }
    for runs in [&old, &new] {
        require(
            runs[0].metrics["executable_sha256"] == runs[1].metrics["executable_sha256"],
            "binary differs within pair",
        )?;
    }
    let mut report = json!({"fresh_same_binary_control":fresh,"schema":"metroflow_event_cost_v1","reference_sha256":sha(REFERENCE.as_bytes()),
        "scope":"One full day per grid and variant. Snapshot counts and backing capacities do not measure cumulative bytes copied. Single-run timings are descriptive."});
    for (k, name) in ["coarse", "fine"].iter().enumerate() {
        report[*name] = compare(&old[k], &new[k]).map_err(|e| format!("{name}: {e}"))?;
    }
    let r1 = refinement(&new[0].day, &new[1].day, 63884., 24)?;
    exact(&r0, &r1, "refinement")?;
    require(r1["passed"] == true, "refinement failed")?;
    report["refinement"] = r1;
    report["refinement_equal"] = json!(true);
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Value {
        json!({
            "clock_event_audit":{"scope":"logical", "boundary_visits":10,"preview_steps":10,"prefix_replays":2,"zero_settlements":20},
            "event_work":{"visits":10,"replays":2,"skipped_settlements":3,"direct_steps":4,"road_evaluations":29,"snapshots":6},
            "preview_workspace":{"storage":"reuse","accepted":4,"rejected":2,"deep_clones":1,"refreshes":5,"snapshots":6,
                "retention_cap_bytes":67108864,"retained_backing_bytes":10,"max_retained_backing_bytes":11,"max_candidate_backing_bytes":12}
        })
    }
    #[test]
    fn validate_fast_selection() {
        let mut e = json!({"observation_env":[[QUEUE,"/example/day.locks.json"]]});
        observed(&e, false).unwrap();
        assert!(observed(&e, true).is_err());
        e["observation_env"] = json!([
            ["METROFLOW_QIM_EVENT_FAST", "1"],
            [QUEUE, "/another/day.locks.json"]
        ]);
        observed(&e, true).unwrap();
        assert!(observed(&e, false).is_err());
        e["observation_env"][0][1] = json!("0");
        assert!(observed(&e, true).is_err());
    }
    #[test]
    fn work_must_balance() {
        let d = fixture();
        let w = work(&d, true).unwrap();
        assert_eq!(w["road_evaluations"], 29);
        assert_eq!(w["snapshots"], 6);
        for ptr in [
            "/clock_event_audit/zero_settlements",
            "/clock_event_audit/boundary_visits",
            "/event_work/direct_steps",
            "/event_work/replays",
            "/event_work/visits",
            "/event_work/road_evaluations",
            "/event_work/skipped_settlements",
            "/event_work/snapshots",
            "/preview_workspace/refreshes",
            "/preview_workspace/accepted",
            "/preview_workspace/rejected",
        ] {
            let mut bad = d.clone();
            *bad.pointer_mut(ptr).unwrap() = json!(u64::MAX);
            assert!(work(&bad, true).is_err(), "accepted {ptr}");
        }
        assert!(work(&d, false).is_err());
        let mut bad = d.clone();
        bad.as_object_mut().unwrap().remove("event_work");
        assert!(work(&bad, true).is_err());
    }
    #[test]
    fn compare_rejects_changed_locks_and_inputs() {
        let reference: Value = serde_json::from_str(REFERENCE).unwrap();
        let case = &reference["anchors"]["coarse"];
        let run = || Run {
            day: json!({"state_digests":case["receipt"]["state_sha256"],"vehicles":{"completed":case["completed_by_mode"]}}),
            locks: json!({"samples":(1..=288).map(|j|json!({"t":300*j,"on_road":0})).collect::<Vec<_>>(),"locked_end":0}),
            inputs: json!({"mm_sha256":"d".repeat(64),"manifest_sha256":"f".repeat(64)}),
            metrics: json!({"wall_s":1.0}),
        };
        let old = run();
        let mut new = run();
        new.metrics["wall_s"] = json!(0.5);
        assert_eq!(
            compare(&old, &new).unwrap()["wall_ratio_baseline_over_fast"],
            2.0
        );
        new.locks["samples"][287]["on_road"] = json!(1);
        assert!(compare(&old, &new)
            .unwrap_err()
            .contains("locks/samples/287/on_road"));
        new = run();
        new.inputs["manifest_sha256"] = json!("e".repeat(64));
        assert!(compare(&old, &new)
            .unwrap_err()
            .contains("inputs/manifest_sha256"));
    }
    #[test]
    fn identify_sample_and_signed_zero() {
        let a = json!({"samples":[{"t":300.0,"on_road":2,"lag_s":0.0}]});
        let mut b = a.clone();
        exact(&a, &b, "locks").unwrap();
        b["samples"][0]["on_road"] = json!(1);
        assert!(exact(&a, &b, "locks")
            .unwrap_err()
            .contains("locks/samples/0/on_road"));
        b = a.clone();
        b["samples"][0]["lag_s"] = json!(-0.0);
        assert!(exact(&a, &b, "locks").is_err());
        b["samples"][0] = json!({});
        assert!(exact(&a, &b, "locks").is_err());
    }
    #[test]
    fn ignore_only_execution_metadata() {
        let mut a = json!({"hourly":[{"sinks":4.0,"wall_s":1.0}],"clock_event_audit":{"scope":"A","preview_steps":1},
            "timing_s":{"simulation":2.0},"state_digests":[{"sha256":"a"}]});
        let mut b = a.clone();
        b["hourly"][0]["wall_s"] = json!(0.5);
        b["clock_event_audit"]["scope"] = json!("B");
        strip_day(&mut a);
        strip_day(&mut b);
        exact(&a, &b, "day").unwrap();
        b["hourly"][0]["sinks"] = json!(3.0);
        assert!(exact(&a, &b, "day")
            .unwrap_err()
            .contains("day/hourly/0/sinks"));
        b = a.clone();
        b["state_digests"][0]["sha256"] = json!("b");
        assert!(exact(&a, &b, "day").is_err());
    }
}
