// Independent receipt reconstruction, no MetroFlow import.
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
const HZ: f64 = 32.;
const DAY: u64 = 86400 * 32;
const CUT: u64 = 17 * 3600 * 32;
fn a(x: &Value) -> &Vec<Value> {
    x.as_array().unwrap()
}
fn n(x: &Value) -> u64 {
    x.as_u64().unwrap()
}
fn f(x: &Value) -> f64 {
    x.as_f64().unwrap()
}
fn st(x: &Value) -> &str {
    x.as_str().unwrap()
}
fn approx(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 1e-9_f64.max(1e-12 * a.abs().max(b.abs())),
        "{a} {b}"
    )
}
fn xy(i: u64) -> (f64, f64) {
    if i >= 16 {
        ((i - 16) as f64 * 300., 0.)
    } else {
        ((i / 8) as f64 * 300., 100.)
    }
}
fn prefix<'a>(v: &'a Value, key: &str, t: u64) -> Vec<&'a Value> {
    a(v).iter().filter(|z| n(&z[key]) < t).collect()
}
fn paths(x: &Value) -> BTreeMap<u64, Vec<Value>> {
    a(&x["choices"])
        .iter()
        .map(|z| (n(&z["run"]), a(&z["selected"]).clone()))
        .collect()
}
fn main() {
    let arg = std::env::args().nth(1).unwrap();
    let dir = Path::new(&arg);
    let mut arms = BTreeMap::<String, Value>::new();
    for name in [
        "fixed",
        "wide",
        "narrow",
        "stale",
        "wide_no_ps",
        "wide_future",
    ] {
        let x: Value =
            serde_json::from_slice(&fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap();
        assert_eq!(x["arm"], name);
        arms.insert(name.into(), x);
    }
    let base = &arms["fixed"];
    let mut out = vec![];
    let (mut nc, mut no, mut np, mut nr, mut checked_rows) = (0u64, 0u64, 0u64, 0u64, 0u64);
    for (name, x) in &arms {
        let input = &x["input"];
        let final_input = &x["final_input"];
        let edges = a(&input["edges"]);
        let trips = a(&input["trips"]);
        let mut canonical = input.clone();
        if name == "wide_future" {
            canonical["incidents"] = base["input"]["incidents"].clone();
            assert_eq!(a(&input["incidents"]).len(), 2);
        }
        assert_eq!(canonical, base["input"]);
        assert_eq!(x["source_sha256"], base["source_sha256"]);
        assert_eq!(x["graph_id"], base["graph_id"]);
        let p = &x["physical"];
        assert_eq!(n(&p["tick"]), DAY);
        assert_eq!(x["quiescent"], true);
        assert_eq!(x["unfinished_tail_entries"], 0);
        assert_eq!(p["active_runs"], 0);
        assert_eq!(p["cancelled_runs"], 0);
        assert_eq!(p["disabled_runs"], 0);
        assert_eq!(n(&p["completed_runs"]), trips.len() as u64);
        assert_eq!(p["requested_cargo_g"], p["delivered_cargo_g"]);
        assert_eq!(p["requested_cargo_g"], 1000000);
        assert_eq!(n(&x["work"]["steps"]), DAY / 4);
        for row in a(&p["road_totals"]) {
            assert_eq!(row[0], row[1]);
        }
        let mut c = final_input.clone();
        c["trips"] = input["trips"].clone();
        assert_eq!(c, *input);
        let ix: BTreeMap<_, _> = edges
            .iter()
            .enumerate()
            .map(|(i, e)| (st(&e["id"]), i))
            .collect();
        let mut pass_by_run: BTreeMap<usize, Vec<&Value>> = BTreeMap::new();
        let mut report_keys = BTreeMap::<(usize, u64), &Value>::new();
        let mut car_pass = 0u64;
        let mut coll = 0u64;
        for z in a(&x["passages"]) {
            let r = n(&z["run"]) as usize;
            let e = n(&z["edge"]) as usize;
            let entered = n(&z["entered"]);
            let exited = n(&z["exited"]);
            assert!(entered < exited && exited <= DAY);
            pass_by_run.entry(r).or_default().push(z);
            np += 1;
            if trips[r]["class"] == "Car" {
                car_pass += 1;
                let k = (e, exited);
                if let Some(old) = report_keys.get(&k) {
                    coll += 1;
                    if n(&z["run"]) < n(&old["run"]) {
                        report_keys.insert(k, z);
                    }
                } else {
                    report_keys.insert(k, z);
                }
            }
        }
        assert_eq!(car_pass, n(&x["car_passages"]));
        assert_eq!(coll, n(&x["same_stamp_collisions"]));
        let mut choice_map = BTreeMap::<usize, &Value>::new();
        let mut expect_changes = vec![];
        let set = &x["settings"];
        let radius = f(&set["radius_m"]);
        let latency = f(&set["latency_s"]);
        let age_max = f(&set["max_age_s"]);
        let speed = f(&set["propagation_mps"]);
        let theta = f(&set["theta_s"]);
        let beta = f(&set["beta"]);
        let mut delivered = 0u64;
        let mut relevant = 0u64;
        let mut bridge_delivered = 0u64;
        let mut changed_by_ps = 0u64;
        let mut bypass_selected = 0;
        let (mut min_delta, mut max_delta) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_pb, mut max_pb) = (f64::INFINITY, f64::NEG_INFINITY);
        let (mut min_age, mut max_age) = (f64::INFINITY, f64::NEG_INFINITY);
        for z in a(&x["choices"]) {
            let r = n(&z["run"]) as usize;
            let edge = n(&z["edge"]) as usize;
            let tick = n(&z["tick"]);
            let t = tick as f64 / HZ;
            assert!(choice_map.insert(r, z).is_none());
            nc += 1;
            assert_eq!(trips[r]["class"], "Car");
            assert_eq!(z["prior_path"], trips[r]["path"]);
            assert_eq!(z["prior_path"][0], edge);
            assert!(edge < 32 && edge % 2 == 0);
            let hub = n(&edges[edge]["to"]);
            assert!(hub == 16 || hub == 17);
            assert_ne!(n(&trips[r]["from"]) / 8, n(&trips[r]["to"]) / 8);
            let (main, by, last) = (
                32 + (hub - 16) as usize,
                34 + (hub - 16) as usize,
                2 * n(&trips[r]["to"]) as usize + 1,
            );
            let obs = &z["observation"];
            approx(f(&obs["time_s"]), t);
            assert_eq!(a(&obs["costs"]).len(), 36);
            let mut seen = BTreeSet::new();
            let mut costs = [0f64; 36];
            let mut local = 0u64;
            let mut count = 0u64;
            for o in a(&obs["costs"]) {
                let e = ix[st(&o["key"]["id"])];
                assert!(seen.insert(e));
                assert_eq!(o["key"]["class"], "car");
                no += 1;
                let (x0, y0) = xy(hub);
                let (x1, y1) = xy(n(&edges[e]["to"]));
                let dist = ((x0 - x1).powi(2) + (y0 - y1).powi(2)).sqrt();
                let best = report_keys
                    .range((e, 0)..=(e, tick))
                    .rev()
                    .find(|((_, k), _)| {
                        let s = *k as f64 / HZ;
                        dist <= radius && s + latency + dist / speed <= t && t - s <= age_max
                    });
                if let Some(((_, stamp), p)) = best {
                    let s = *stamp as f64 / HZ;
                    approx(f(&o["stamp_s"]), s);
                    approx(f(&o["age_s"]), t - s);
                    approx(f(&o["delivered_s"]), s + latency + dist / speed);
                    assert_eq!(o["population"], trips[n(&p["run"]) as usize]["id"]);
                    assert_eq!(o["version"], x["graph_id"]);
                    approx(
                        f(&o["seconds"]),
                        (n(&p["exited"]) - n(&p["entered"])) as f64 / HZ,
                    );
                    count += 1;
                    delivered += 1;
                    min_age = min_age.min(t - s);
                    max_age = max_age.max(t - s);
                    if [main, by, last].contains(&e) {
                        local += 1;
                    }
                    if e == main || e == by {
                        bridge_delivered += 1;
                    }
                } else {
                    assert_eq!(o["source"], "DECLARED_PRIOR");
                    assert!(
                        o["stamp_s"].is_null()
                            && o["age_s"].is_null()
                            && o["delivered_s"].is_null()
                    );
                    approx(f(&o["seconds"]), n(&edges[e]["length_m"]) as f64 / 10.);
                }
                costs[e] = f(&o["seconds"]);
            }
            assert_eq!(local, n(&z["suffix_delivered_links"]));
            relevant += local;
            approx(f(&obs["coverage_fraction"]), count as f64 / 36.);
            let decision = &z["decision"];
            let al = a(&decision["alternatives"]);
            assert_eq!(al.len(), 2);
            let mut prob_sum = 0.;
            for b in al {
                let e = ix[st(&b["suffix"][0])];
                assert!(e == main || e == by);
                assert_eq!(b["suffix"][1], edges[last]["id"]);
                assert_eq!(a(&b["suffix"]).len(), 2);
                let l = n(&edges[e]["length_m"]) as f64;
                let ll = n(&edges[last]["length_m"]) as f64;
                let ps = (l + ll / 2.) / (l + ll);
                approx(f(&b["path_size"]), ps);
                approx(f(&b["generalized_cost_s"]), costs[e] + costs[last]);
                approx(f(&b["travel_time_s"]), costs[e] + costs[last]);
                prob_sum += f(&b["probability"]);
            }
            approx(prob_sum, 1.);
            let delta = costs[by] - costs[main];
            let p0 = 1. / (1. + (delta / theta).exp());
            let pb = 1. / (1. + (delta / theta - beta * (36f64 / 35.).ln()).exp());
            approx(pb, f(&z["bypass_probability"]));
            approx(p0, f(&z["same_snapshot_uncorrected_probability"]));
            let u = ((r as u64 * 2654435761 % 65536) as f64 + 0.5) / 65536.;
            approx(u, f(&z["quantile"]));
            let sel = if u < pb {
                bypass_selected += 1;
                by
            } else {
                main
            };
            assert_eq!(z["selected"], json!([edge, sel, last]));
            if (u < p0) != (u < pb) {
                changed_by_ps += 1;
            }
            min_delta = min_delta.min(delta);
            max_delta = max_delta.max(delta);
            min_pb = min_pb.min(pb);
            max_pb = max_pb.max(pb);
            if z["selected"] != z["prior_path"] {
                expect_changes.push(json!({"run":r,"edge":edge,"tick":tick,"old":z["prior_path"],"new":z["selected"],"whole_rank":7680}));
            }
        }
        assert_eq!(x["changes"], json!(expect_changes));
        nr += expect_changes.len() as u64;
        for (i, r) in trips.iter().enumerate() {
            let y = &final_input["trips"][i];
            let mut q = y.clone();
            q["path"] = r["path"].clone();
            assert_eq!(q, *r);
            if let Some(z) = choice_map.get(&i) {
                assert_eq!(y["path"], z["selected"]);
            } else {
                assert_eq!(y["path"], r["path"]);
            }
            let passages = &pass_by_run[&i];
            let path = a(&y["path"]);
            assert_eq!(passages.len(), path.len());
            assert_eq!(
                path,
                &passages
                    .iter()
                    .map(|z| z["edge"].clone())
                    .collect::<Vec<_>>()
            );
            for pair in passages.windows(2) {
                assert_eq!(pair[0]["exited"], pair[1]["entered"]);
            }
            let run = &p["runs"][i];
            assert_eq!(run["actual_arrival"], passages.last().unwrap()["exited"]);
            assert_eq!(run["actual_depart"], r["depart"]);
            let w = match st(&r["class"]) {
                "Car" => 7680,
                "Bus" => 15360,
                "Truck" => 19200,
                _ => panic!(),
            };
            assert_eq!(n(&run["delivered"]), w);
            if let Some(z) = choice_map.get(&i) {
                assert!(
                    n(&passages[0]["entered"]) <= n(&z["tick"])
                        && n(&z["tick"]) < n(&passages[0]["exited"])
                );
            }
        }
        let mut elapsed = 0u64;
        let mut req = 0u64;
        let mut complete = 0u64;
        let mut access = [[0u64; 2]; 16];
        let mut m = BTreeMap::<String, [u64; 3]>::new();
        let rows = a(&x["observables"]["rows"]);
        let people: BTreeMap<_, _> = a(&input["people"])
            .iter()
            .enumerate()
            .map(|(i, r)| (st(&r["id"]), i))
            .collect();
        let mut mode_elapsed = BTreeMap::<String, u64>::new();
        for (i, row) in rows.iter().enumerate() {
            let rr = a(row);
            assert_eq!(rr[..5], a(&base["observables"]["rows"][i])[..5]);
            assert_eq!(n(&rr[0]), i as u64);
            checked_rows += 1;
            let mode = st(&rr[2]);
            let b = m.entry(mode.into()).or_default();
            b[0] += 1;
            let done = a(&rr[5]);
            if mode == "Stationary" {
                assert!(done.is_empty());
                continue;
            }
            let times = a(&rr[4]);
            assert_eq!(times.len(), 2);
            assert_eq!(done.len(), 2);
            let t0 = n(&times[0]);
            let t1 = n(&times[1]);
            let a0 = n(&done[0]);
            let a1 = n(&done[1]);
            assert!(a0 >= t0 && a1 >= t1 && a1 >= a0 + 3600 * 32 && a1 <= DAY);
            if mode == "Car" || mode == "Bus" {
                let id = format!("r{i:06}");
                let j = people[id.as_str()];
                assert_eq!(p["people"][j]["completed"], rr[5]);
                for (k, l) in a(&input["people"][j]["legs"]).iter().enumerate() {
                    let run = n(&l["rides"][0]) as usize;
                    assert_eq!(
                        n(&done[k]),
                        n(&p["runs"][run]["actual_arrival"]) + n(&l["access_out"])
                    );
                }
            } else {
                assert_eq!(rr[5], base["observables"]["rows"][i][5]);
            }
            let dt = a0 - t0 + a1 - t1;
            elapsed += dt;
            *mode_elapsed.entry(mode.into()).or_default() += dt;
            req += 2;
            complete += 2;
            b[1] += 2;
            b[2] += 2;
            let h = n(&rr[1]) as usize;
            access[h][1] += 1;
            access[h][0] += u64::from(a0 <= 43200 * 32 && a0 - t0 <= 120 * 32);
        }
        let met = &x["observables"]["metrics"];
        assert_eq!(met["requested"], req);
        assert_eq!(met["completed"], complete);
        assert_eq!(met["censored"], 0);
        assert_eq!(met["truncated_ticks"], elapsed);
        assert_eq!(met["access"], json!(access));
        assert_eq!(met["by_mode"], json!(m));
        assert_eq!(req, 1200);
        assert_eq!(
            x["observables"]["source_od_sha256"],
            base["observables"]["source_od_sha256"]
        );
        let finite = |x: f64| if x.is_finite() { json!(x) } else { Value::Null };
        out.push(json!({"arm":name,"choices":choice_map.len(),"changes":expect_changes.len(),"bypass_selected":bypass_selected,
   "all_delivered":delivered,"suffix_delivered":relevant,"bridge_delivered":bridge_delivered,"same_snapshot_ps_choice_changes":changed_by_ps,
   "cost_difference_min_s":finite(min_delta),"cost_difference_max_s":finite(max_delta),"bypass_probability_min":finite(min_pb),"bypass_probability_max":finite(max_pb),
   "delivered_age_min_s":finite(min_age),"delivered_age_max_s":finite(max_age),
   "requested":req,"completed":complete,"truncated_ticks":elapsed,"mean_elapsed_s":elapsed as f64/HZ/req as f64,"mode_elapsed_ticks":mode_elapsed,
   "fast_access_good":access.iter().map(|a|a[0]).sum::<u64>(),"fast_access_total":access.iter().map(|a|a[1]).sum::<u64>(),
   "partial_consider":x["audit"]["partial_consider"],"state_sha256":p["state_sha"]}));
    }
    let w = &arms["wide"];
    let ftr = &arms["wide_future"];
    let mut pre = BTreeMap::new();
    for (k, t) in [
        ("choices", "tick"),
        ("changes", "tick"),
        ("passages", "exited"),
    ] {
        let a = prefix(&w[k], t, CUT);
        let b = prefix(&ftr[k], t, CUT);
        assert_eq!(a, b, "{}", k);
        pre.insert(k, a.len());
    }
    let a = prefix(&w["physical"]["events"], "tick", CUT);
    let b = prefix(&ftr["physical"]["events"], "tick", CUT);
    assert_eq!(a, b);
    pre.insert("physical_events", a.len());
    let wp = paths(w);
    assert_eq!(wp, paths(&arms["narrow"]));
    assert_eq!(wp, paths(&arms["stale"]));
    assert_eq!(w["physical"], arms["narrow"]["physical"]);
    assert_eq!(w["physical"], arms["stale"]["physical"]);
    let nop = paths(&arms["wide_no_ps"]);
    assert_eq!(
        wp.keys().collect::<Vec<_>>(),
        nop.keys().collect::<Vec<_>>()
    );
    let diff: Vec<_> = wp
        .iter()
        .filter(|(k, v)| nop[*k] != **v)
        .map(|(k, _)| *k)
        .collect();
    assert!(!diff.is_empty());
    assert_ne!(w["physical"]["state_sha"], ftr["physical"]["state_sha"]);
    println!(
        "{}",
        json!({"scope":"independent raw causal history, path-size/logit, exact route/passages, manifest owner clocks, realized prefix audit; not independent full traffic integrator","arms":out,"choices":nc,"link_observations":no,"passages":np,"route_changes":nr,"owner_day_records":checked_rows,"future_prefix_equal":pre,"wide_vs_no_ps_actual_different_runs":diff,"wide_narrow_stale_physical_equal":true})
    );
}
