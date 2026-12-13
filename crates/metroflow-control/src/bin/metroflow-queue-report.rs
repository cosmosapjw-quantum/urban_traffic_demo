//! Recheck full-day evidence, independently of the simulator, then compare grids.
use metroflow_control::{file_sha, qim_acceptance::refinement, read_json, require, Result};
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::Path};
fn n(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64().ok_or_else(|| format!("invalid {k}"))
}
fn real(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64()
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("invalid {k}"))
}
fn rows<'a>(v: &'a Value, k: &str) -> Result<&'a Vec<Value>> {
    v[k].as_array().ok_or_else(|| format!("invalid {k}"))
}
fn check(l: &Value, road: u64) -> Result<Value> {
    require(
        l["schema"] == "metroflow_queue_bound_v1" && l["sample_s"] == 300,
        "invalid observation format",
    )?;
    let mut cells = BTreeSet::new();
    let mut vehicles = BTreeSet::new();
    let mut cycles = vec![];
    let mut add = [(0usize, 0usize); 289];
    for c in rows(l, "cycles")? {
        let t = real(c, "first_sample_s")?;
        require(
            t > 0. && t <= 86400. && t % 300. == 0.,
            "invalid witness time",
        )?;
        let e = rows(c, "edges")?;
        require(!e.is_empty(), "empty cycle")?;
        let mut low = u64::MAX;
        for (i, a) in e.iter().enumerate() {
            let src = n(a, "from")?;
            let dest = n(a, "to")?;
            let id = n(a, "vehicle")?;
            require(
                src < u32::MAX as u64
                    && id < u32::MAX as u64
                    && cells.insert(src)
                    && vehicles.insert(id)
                    && dest == n(&e[(i + 1) % e.len()], "from")?,
                "cycle topology or duplicate ID",
            )?;
            low = low.min(src);
            let storage = real(a, "target_storage_m")?;
            let used = n(a, "target_used_m")?;
            let need = n(a, "required_m")?;
            let avail = (storage - used as f64).max(0.) + 1e-9;
            require(
                used <= u32::MAX as u64
                    && used >= n(&e[(i + 1) % e.len()], "required_m")?
                    && need <= 65535
                    && avail < need as f64
                    && n(a, "available_integer_m")? == avail.floor() as u64
                    && a["target_return_queue_empty"] == true,
                "invalid space inequality",
            )?;
        }
        require(low == n(c, "min_cell")?, "cycle label")?;
        let mark = &mut add[t as usize / 300];
        mark.0 += 1;
        mark.1 += e.len();
        cycles.push(json!({"min_cell":low,"time_s":t,"length":e.len()}));
    }
    let samples = rows(l, "samples")?;
    require(samples.len() == 288, "incomplete time series")?;
    let (mut nc, mut ne, mut mass, mut locked) = (0, 0, 0, 0);
    let mut first = Value::Null;
    for (i, r) in samples.iter().enumerate() {
        let t = ((i + 1) * 300) as f64;
        nc += add[i + 1].0;
        ne += add[i + 1].1;
        let b = n(r, "locked_vehicles")?;
        let q = n(r, "locked_cells")?;
        require(
            real(r, "t")? == t
                && n(r, "cycles")? == nc as u64
                && n(r, "cyclic_cells")? == ne as u64
                && q >= ne as u64
                && q >= locked
                && b >= mass
                && b >= q
                && b <= n(r, "on_road")?
                && (b == 0) == (nc == 0)
                && (b == 0) == (q == 0),
            "sample violates graph or inventory",
        )?;
        for k in ["ready_heads", "busy_heads", "red_heads"] {
            require(n(r, k)? <= q, "excess heads")?;
        }
        if first.is_null() && b > 0 {
            first = json!(t);
        }
        mass = b;
        locked = q;
    }
    require(
        n(&samples[287], "on_road")? == road
            && mass == n(l, "locked_end")?
            && l["first_sample_s"] == first,
        "end stock or first time",
    )?;
    Ok(
        json!({"first_sample_s":first,"cycles":cycles,"locked_vehicles":mass,"locked_cells":locked,"cyclic_cells":ne,"on_road":road,"audit_s":real(l,"audit_s")?,"scan_s":real(l,"scan_s")?,"graph_s":real(l,"graph_s")?}),
    )
}
fn canonical_policy(group: &str, old: &str) -> Result<String> {
    require(
        matches!(group, "base" | "gain300" | "causal" | "events" | "anchors"),
        "invalid group",
    )?;
    require(!old.contains(";clock="), "reference spec already has clock")?;
    let mut policy = old.to_owned();
    if matches!(group, "causal" | "events" | "anchors") {
        require(
            policy.contains(";source=event;"),
            "reference spec missing source=event",
        )?;
        policy = policy.replace(";source=event;", ";source=causal;");
    }
    if matches!(group, "events" | "anchors") {
        require(
            policy.contains(";transfers=live;"),
            "reference spec missing transfers=live",
        )?;
        policy = policy.replace(
            ";transfers=live;",
            &format!(";transfers=live;clock={group};"),
        );
    }
    Ok(policy)
}

fn validate_observation_env(group: &str, exec: &Value, locks_sha: &Value) -> Result<bool> {
    require(
        matches!(group, "base" | "gain300" | "causal" | "events" | "anchors"),
        "invalid group",
    )?;
    require(
        exec["observed_file_sha256"]["METROFLOW_QIM_QUEUE_CERT"] == *locks_sha,
        "queue observation digest mismatch",
    )?;
    let vars = rows(exec, "observation_env")?;
    let mut cert_count = 0usize;
    let mut fast_count = 0usize;
    for entry in vars {
        let pair = entry
            .as_array()
            .filter(|a| a.len() == 2)
            .ok_or("malformed observation_env entry")?;
        let key = pair[0].as_str().ok_or("observation_env key")?;
        let val = pair[1].as_str().ok_or("observation_env value")?;
        match key {
            "METROFLOW_QIM_QUEUE_CERT" => {
                require(val.ends_with("/day.locks.json"), "unexpected queue cert path")?;
                cert_count += 1;
            }
            "METROFLOW_QIM_EVENT_FAST" => {
                require(
                    group == "anchors" && val == "1",
                    "invalid METROFLOW_QIM_EVENT_FAST selector",
                )?;
                fast_count += 1;
            }
            _ => return Err(format!("unexpected observation selector {key}")),
        }
    }
    require(
        cert_count == 1 && fast_count <= 1,
        "duplicate or missing observation selector",
    )?;
    Ok(fast_count == 1)
}

fn one(dir: &Path, group: &str, step: f64, old: &Path) -> Result<(Value, Value)> {
    let d = read_json(&dir.join("day.json"))?;
    let l = read_json(&dir.join("day.locks.json"))?;
    let s = read_json(&dir.join("summary.json"))?;
    let inputs = read_json(&dir.join("inputs.json"))?;
    let exec = read_json(&dir.join("day.execution.json"))?;
    for (key, file) in [
        ("receipt_sha256", "day.json"),
        ("locks_sha256", "day.locks.json"),
        ("launch_sha256", "day.execution.json"),
    ] {
        require(file_sha(&dir.join(file))? == s[key], "file digest mismatch")?;
    }
    let b = &l["binding"];
    let mid = b["manifest_static_identity"].as_str().ok_or("manifest")?;
    require(
        mid.len() == 64
            && d["original_identity"]
                .as_str()
                .and_then(|s| s.split(':').nth(1))
                == Some(mid)
            && b["run_spec"] == d["run_spec"]
            && b["model_identity"] == d["model_identity"]
            && s["group"] == group
            && d["step_s"] == step
            && s["step_s"] == step
            && d["time_s"] == 86400.
            && exec["observed_file_sha256"]["METROFLOW_QIM_QUEUE_CERT"] == s["locks_sha256"]
            && d["executable_sha256"] == exec["sha256"]
            && inputs["manifest_sha256"] == d["manifest_sha256"],
        "binding mismatch",
    )?;
    let h = rows(&d, "state_digests")?;
    require(
        h.len() == 4 && l["digests"] == s["state_sha256"] && rows(&l, "digests")?.len() == 4,
        "digest count",
    )?;
    for (i, t) in [28800., 43200., 64800., 86400.].iter().enumerate() {
        require(
            h[i]["time_s"] == *t
                && h[i]["sha256"] == l["digests"][i]
                && h[i]["sha256"]
                    .as_str()
                    .is_some_and(|x| x.len() == 64 && x.bytes().all(|c| c.is_ascii_hexdigit())),
            "state digest mismatch",
        )?;
    }
    if matches!(group, "base" | "gain300") {
        require(
            s["reference_digest_match"] == true && inputs["reference_states"] == l["digests"],
            "baseline mismatch",
        )?;
    }
    let v = &d["vehicles"];
    let mut x = check(&l, n(v, "on_road")?)?;
    let (cell, stem) = match (group == "gain300", step == 0.625) {
        (false, false) => ("connected", "static"),
        (false, true) => ("fine-standard", "static"),
        (true, false) => ("gain300", "dynamic"),
        (true, true) => ("fine-gain300", "dynamic"),
    };
    let source = old.join(cell);
    let previous = source.join(format!("{stem}.json"));
    let inventory = read_json(Path::new(
        "results/q08_release_candidate_20261209/s3/inventory.json",
    ))?;
    let reference = &inventory["executions"][format!("{cell}/{stem}.execution.json")];
    require(
        reference == &inputs["reference"] && file_sha(&previous)? == reference["receipt_sha256"],
        "old reference mismatch",
    )?;
    let day = read_json(&previous)?;
    let manifest = source.join("closure0.manifest.sparse.json");
    let raw = read_json(&manifest)?;
    let frozen = &raw["static"];
    let policy = canonical_policy(group, day["run_spec"].as_str().ok_or("missing policy")?)?;
    require(
        policy == d["run_spec"]
            && file_sha(&manifest)? == d["manifest_sha256"]
            && day["manifest_sha256"] == d["manifest_sha256"]
            && frozen["city_identity"] == b["city_identity"]
            && frozen["identity"] == mid
            && exec["args"] == inputs["argv"]
            && exec["exit_code"] == 0
            && inputs["step_s"] == step
            && inputs["group"] == group
            && day["integerization"] == d["integerization"]
            && day["multimodal"]["input_identity"] == d["multimodal"]["input_identity"],
        "policy or frozen manifest mismatch",
    )?;
    let hashes: Vec<_> = rows(&day, "state_digests")?
        .iter()
        .map(|h| &h["sha256"])
        .collect();
    require(
        json!(hashes) == inputs["reference_states"],
        "historical digests mismatch",
    )?;
    for (idx, c) in rows(&l, "cycles")?.iter().enumerate() {
        x["cycles"][idx]["static_relaxation"] = relax(c, frozen)?;
    }
    x["clock_event_audit"] = d["clock_event_audit"].clone();
    let fast = validate_observation_env(group, &exec, &s["locks_sha256"])?;
    if matches!(group, "events" | "anchors") {
        x["road_segment_evaluations"] = json!(physical_cost(&d, fast)?);
        if fast {
            x["event_work"] = d["event_work"].clone();
        }
    } else {
        require(
            d.get("clock_event_audit").is_none() && d.get("event_work").is_none(),
            "unexpected event audit on slab clock",
        )?;
    }
    let pending = n(v, "pending_entry")?;
    let completed = rows(v, "completed")?.iter().try_fold(0u64, |s, a| {
        s.checked_add(a.as_u64().ok_or("invalid completion")?)
            .ok_or("completion overflow")
    })?;
    require(
        completed
            .checked_add(pending)
            .and_then(|a| a.checked_add(n(v, "on_road").ok()?))
            == Some(n(v, "trips_created")?),
        "unbalanced vehicle ledger",
    )?;
    let trips = n(&d["integerization"], "car_vehicles_integer")?;
    let cars = n(
        &d["car_travel_time_s"]["outward_release_to_completion"],
        "count",
    )?;
    require(trips == 28613 && cars <= trips, "outward accounting")?;
    x["outward_unfinished"] = json!(trips - cars);
    x["pending_entry"] = json!(pending);
    x["transit_completed"] = d["multimodal"]["by_mode"]["transit"]["completed"].clone();
    let pt = &d["multimodal"]["by_mode"]["transit"];
    for k in ["requested", "unreachable", "unfinished", "stranded"] {
        x[format!("transit_{k}")] = json!(n(pt, k)?);
    }
    x["completed_by_mode"] = v["completed"].clone();
    x["peak_rss_bytes"] = d["peak_rss_bytes"].clone();
    x["receipt"] = s;
    x["city_identity"] = b["city_identity"].clone();
    x["executable_sha256"] = d["executable_sha256"].clone();
    Ok((d, x))
}
#[path = "queue_report/trials.rs"]
mod trials;
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().collect();
    if a.get(1).is_some_and(|arg| arg == "--trials") {
        return trials::evaluate(&a);
    }
    require(
        a.len() >= 4,
        "usage: metroflow-queue-report RUN_ROOT OLD GROUP...",
    )?;
    let mut result = json!({});
    let mut ident = None;
    let old = Path::new(&a[2]);
    for g in &a[3..] {
        require(
            matches!(g.as_str(), "base" | "gain300" | "causal" | "events" | "anchors")
                && result.get(g).is_none(),
            "invalid group",
        )?;
        let dir = Path::new(&a[1]).join(format!("{g}-pair")).join(g);
        let (c, x) = one(&dir.join("coarse"), g, 1.25, old)?;
        let (f, y) = one(&dir.join("fine"), g, 0.625, old)?;
        for item in [&x, &y] {
            let key = (&item["city_identity"], &item["executable_sha256"]);
            let current = json!(key);
            require(
                ident.get_or_insert(current.clone()) == &current,
                "mixed city or executable",
            )?;
        }
        result[g] = json!({"coarse":x,"fine":y,"refinement":refinement(&c,&f,63884.,24)?});
        let u = read_json(&dir.join("coarse/day.locks.json"))?;
        let v = read_json(&dir.join("fine/day.locks.json"))?;
        let diffs = rows(&u, "samples")?
            .iter()
            .zip(rows(&v, "samples")?)
            .map(|(a, b)| Ok(n(a, "on_road")?.abs_diff(n(b, "on_road")?)))
            .collect::<Result<Vec<_>>>()?;
        result[g]["road_stock_comparison"] = json!({"samples":diffs.len(),"different":diffs.iter().filter(|x|**x!=0).count(),"max_absolute_vehicles":diffs.iter().max()});
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}
// At first detection only. No claim about service, signals or future locks.
fn relax(c: &Value, frozen: &Value) -> Result<Value> {
    let mut best = u64::MAX;
    let mut targets = vec![];
    for edge in rows(c, "edges")? {
        let j = n(edge, "to")? as usize;
        let cap = real(edge, "target_storage_m")?;
        let occ = n(edge, "target_used_m")? as f64;
        let need = n(edge, "required_m")? as f64;
        require(
            frozen["groups"][j][4].as_f64() == Some(cap),
            "capacity differs from input",
        )?;
        let fits = |k: u64| ((cap + k as f64) - occ).max(0.) + 1e-9 >= need;
        let (mut lo, mut hi) = (0u64, n(edge, "target_used_m")? + n(edge, "required_m")?);
        require(!fits(lo) && fits(hi), "no bracket")?;
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if fits(mid) {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        if hi < best {
            best = hi;
            targets.clear();
        }
        if hi == best {
            targets.push(
                json!({"cell":j,"link":frozen["link_ids"][j].as_str().ok_or("missing link")?}),
            );
        }
    }
    require(!targets.is_empty(), "no minimum")?;
    Ok(json!({"integer_m":best,"tied_targets":targets}))
}
#[cfg(test)]
mod adversarial {
    use super::*;
    #[test]
    fn rejects_false_positives() {
        let l: Value = serde_json::from_str(include_str!(
            "../../../../results/q08_queue_research_20261212/base-fine.json"
        ))
        .unwrap();
        assert!(check(&l, 11348).is_ok());
        for (ptr, x) in [
            ("/cycles/0/edges/0/target_used_m", json!(250)),
            ("/cycles/0/edges/0/target_return_queue_empty", json!(false)),
            ("/cycles/0/edges/0/to", json!(0)),
            (
                "/cycles/0/edges/1/vehicle",
                l["cycles"][0]["edges"][0]["vehicle"].clone(),
            ),
            ("/cycles/0/first_sample_s", json!(39600.)),
            ("/samples/287/t", json!(86399.)),
            ("/samples/287/locked_vehicles", json!(11349)),
            ("/samples/287/locked_cells", json!(0)),
            ("/samples/287/locked_vehicles", json!(0)),
            ("/first_sample_s", Value::Null),
        ] {
            let mut bad = l.clone();
            *bad.pointer_mut(ptr).unwrap() = x;
            assert!(check(&bad, 11348).is_err(), "accepted {ptr}");
        }
        let mut bad = l.clone();
        bad["samples"].as_array_mut().unwrap().pop();
        assert!(check(&bad, 11348).is_err());
    }
    #[test]
    fn threshold_is_minimal_and_ties_are_retained() {
        let c = json!({"edges":[{"to":0,"required_m":5,"target_storage_m":9.0,"target_used_m":5},{"to":1,"required_m":5,"target_storage_m":9.5,"target_used_m":5}]});
        let mut m = json!({"groups":[[0,0,0,0,9.0],[0,0,0,0,9.5]],"link_ids":["a","b"]});
        let a = relax(&c, &m).unwrap();
        assert_eq!(a["integer_m"], 1);
        assert_eq!(a["tied_targets"].as_array().unwrap().len(), 2);
        m["groups"][0][4] = json!(8.9);
        assert!(relax(&c, &m).is_err());
    }
}

fn event_cost(a: &Value) -> Result<u64> {
    let visits = n(a, "boundary_visits")?;
    let replays = n(a, "prefix_replays")?;
    require(
        visits > 0
            && n(a, "preview_steps")? == visits
            && Some(n(a, "zero_settlements")?) == visits.checked_mul(2)
            && replays <= visits,
        "inconsistent event work",
    )?;
    visits
        .checked_mul(3)
        .and_then(|v| v.checked_add(replays))
        .ok_or_else(|| "event count overflow".into())
}
#[test]
fn each_event_settles_twice_and_previews_once() {
    let mut a =
        json!({"boundary_visits":4,"preview_steps":4,"zero_settlements":8,"prefix_replays":3});
    assert_eq!(event_cost(&a).unwrap(), 15);
    a["prefix_replays"] = json!(5);
    assert!(event_cost(&a).is_err());
    a["prefix_replays"] = json!(0);
    a["zero_settlements"] = json!(7);
    assert!(event_cost(&a).is_err());
}
#[test]
fn account_physical_work_independently() {
    let mut d = json!({
        "clock_event_audit":{"scope":"logical","boundary_visits":4,"preview_steps":4,"zero_settlements":8,"prefix_replays":3},
        "event_work":{"visits":4,"skipped_settlements":2,"direct_steps":1,"snapshots":3,"replays":3,"road_evaluations":13},
        "preview_workspace":{"storage":"reuse","snapshots":3,"accepted":0,"rejected":3,"deep_clones":1,"refreshes":2,
           "retention_cap_bytes":67108864,"retained_backing_bytes":3,"max_retained_backing_bytes":4,"max_candidate_backing_bytes":4}
    });
    assert_eq!(physical_cost(&d, true).unwrap(), 13);
    assert!(physical_cost(&d, false).is_err());
    d["preview_workspace"]["snapshots"] = json!(4);
    assert!(physical_cost(&d, true).is_err());
    d.as_object_mut().unwrap().remove("event_work");
    assert_eq!(physical_cost(&d, false).unwrap(), 15);
    assert!(physical_cost(&d, true).is_err());
}
fn physical_cost(d: &Value, fast: bool) -> Result<u64> {
    if fast {
        let counts = metroflow_control::event_work::work(d, true)?;
        n(&counts, "road_evaluations")
    } else {
        require(d.get("event_work").is_none(), "unrecorded fast work")?;
        event_cost(&d["clock_event_audit"])
    }
}

#[cfg(test)]
mod events_and_selectors {
    use super::*;
    #[test]
    fn events_policy_and_output_binding_reject_bad_selectors() {
        let old = "kw;source=event;transfers=live;mm=x";
        assert_eq!(
            canonical_policy("events", old).unwrap(),
            "kw;source=causal;transfers=live;clock=events;mm=x"
        );
        assert_eq!(
            canonical_policy("anchors", old).unwrap(),
            "kw;source=causal;transfers=live;clock=anchors;mm=x"
        );
        assert_eq!(
            canonical_policy("causal", old).unwrap(),
            "kw;source=causal;transfers=live;mm=x"
        );
        assert_eq!(canonical_policy("base", old).unwrap(), old);
        assert!(canonical_policy("unknown", old).is_err());
        assert!(
            canonical_policy("events", "kw;source=event;transfers=live;clock=anchors;mm=x")
                .is_err()
        );

        let lock_sha = json!("a".repeat(64));
        let plain_exec = json!({
            "observation_env": [["METROFLOW_QIM_QUEUE_CERT", "/tmp/x/day.locks.json"]],
            "observed_file_sha256": {"METROFLOW_QIM_QUEUE_CERT": lock_sha}
        });
        assert!(!validate_observation_env("events", &plain_exec, &lock_sha).unwrap());
        assert!(!validate_observation_env("causal", &plain_exec, &lock_sha).unwrap());
        assert!(!validate_observation_env("anchors", &plain_exec, &lock_sha).unwrap());

        let fast_exec = json!({
            "observation_env": [
                ["METROFLOW_QIM_QUEUE_CERT", "/tmp/x/day.locks.json"],
                ["METROFLOW_QIM_EVENT_FAST", "1"]
            ],
            "observed_file_sha256": {"METROFLOW_QIM_QUEUE_CERT": lock_sha}
        });
        assert!(validate_observation_env("anchors", &fast_exec, &lock_sha).unwrap());
        for group in ["events", "causal", "base", "gain300"] {
            assert!(
                validate_observation_env(group, &fast_exec, &lock_sha).is_err(),
                "accepted fast flag on {group}"
            );
        }

        let mut bad_val = fast_exec.clone();
        bad_val["observation_env"][1][1] = json!("0");
        assert!(validate_observation_env("anchors", &bad_val, &lock_sha).is_err());

        let mut bad_sha = plain_exec.clone();
        bad_sha["observed_file_sha256"]["METROFLOW_QIM_QUEUE_CERT"] = json!("b".repeat(64));
        assert!(validate_observation_env("events", &bad_sha, &lock_sha).is_err());

        let mut bad_extra = plain_exec.clone();
        bad_extra["observation_env"]
            .as_array_mut()
            .unwrap()
            .push(json!(["UNKNOWN_FLAG", "1"]));
        assert!(validate_observation_env("events", &bad_extra, &lock_sha).is_err());
    }
}
