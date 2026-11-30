//! Independent source/receipt audit; no MetroFlow traffic module imports.
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
const Q: u64 = 16_000_000_000;
const HZ: u64 = 32;
const STEP: u64 = 4;
const R: u64 = 3600;
const DAY: u64 = 86400;
fn a(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}
fn n(v: &Value) -> u64 {
    v.as_u64().unwrap()
}
fn exact(v: &Value) -> u64 {
    let x = v.as_f64().unwrap();
    assert!(x >= 0. && x.fract() == 0.);
    x as u64
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
fn rat(v: &Value) -> BigRational {
    BigRational::from_float(f(v)).unwrap()
}
fn rr(x: u64) -> BigRational {
    BigRational::from_integer(BigInt::from(x))
}
fn ceil(x: BigRational) -> u64 {
    x.ceil().to_integer().to_u64().unwrap()
}
fn floor(x: BigRational) -> u64 {
    assert!(x >= BigRational::zero());
    x.floor().to_integer().to_u64().unwrap()
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn road_law(row: &Value) -> [u64; 4] {
    let l = rat(&row[0]);
    let v = rat(&row[1]);
    let fw = ceil(l.clone() * rr(HZ) / (v * rr(STEP)));
    let bw = ceil(l * rr(HZ) / rr(5 * STEP));
    let c = floor(rat(&row[2]).min(rat(&row[3])) * rr(5 * STEP) * rr(Q) / rr(HZ))
        .min(floor(rat(&row[4]) * rr(Q)) / (fw + bw));
    [fw, bw, c, c * (fw + bw)]
}
fn main() {
    let arg: Vec<_> = std::env::args().collect();
    let root = Path::new(&arg[1]);
    let data: Value = serde_json::from_slice(&fs::read(&arg[2]).unwrap()).unwrap();
    let mut total_cohorts = 0;
    let mut source_q = 0;
    let mut pair_count = 0;
    let mut selected_count = 0;
    let mut legs = 0;
    let mut events = 0;
    let mut routes = 0;
    let mut laws = 0;
    let mut source_group_count = 0;
    let mut output = vec![];
    let mut pooled = [0u64; 2];
    let mut total_selected = 0u64;
    for case in a(&data["cases"]) {
        let name = s(&case["case"]);
        let sel = &case["selection"];
        let raw = fs::read(root.join(format!(
            "artifacts/akm3_k11_original_preflight_20261130/manifests/{name}.dt10.json"
        )))
        .unwrap();
        assert_eq!(hash(&raw), s(&sel["source_sha256"]));
        let m: Value = serde_json::from_slice(&raw).unwrap();
        let cal = &m["calendar"];
        let st = &m["static"];
        let label = |i: u64| s(&cal["labels"][i as usize]);
        let dwell = exact(&cal["config"][3]);
        assert_eq!(dwell, n(&sel["dwell_s"]));
        let activities: BTreeMap<_, _> = a(&st["activities"])
            .iter()
            .map(|x| {
                let mx = a(&x[5]).iter().map(|z| f(&z[0])).fold(f(&x[6]), f64::max);
                (s(&x[0]), (s(&x[1]), s(&x[3]), mx.ceil() as u64))
            })
            .collect();
        let intra: BTreeSet<_> = a(&cal["laws"])
            .iter()
            .map(|x| (n(&x[0]), n(&x[1]), n(&x[2])))
            .collect();
        let win = |i: u64| {
            let p = &cal["profiles"][i as usize];
            assert_eq!(a(p).len(), 1);
            [exact(&p[0][0]), exact(&p[0][1])]
        };
        let pairs = a(&sel["pairs"]);
        assert_eq!(pairs.len(), 12);
        assert_eq!(n(&sel["examined_groups"]), 12);
        let expected_groups: BTreeSet<_> = pairs
            .iter()
            .map(|p| (s(&p["od"][0]), s(&p["od"][1])))
            .collect();
        let mut found = BTreeMap::<(&str, &str), Vec<Value>>::new();
        let mut groups = BTreeMap::<(&str, &str), u64>::new();
        let mut cohort_id = 0u64;
        let mut count = 0u64;
        let mut sum = 0u64;
        let mut iq = 0u64;
        let mut same = 0u64;
        for h in a(&cal["homes"]) {
            let hid = n(&h[0]);
            let hm = exact(&h[1]);
            let home = activities[label(hid)];
            for t in a(&cal["targets"]) {
                let purpose = n(&t[0]);
                let out = win(n(&t[1]));
                let back = win(n(&t[2]));
                let total = exact(&t[3]);
                for d in a(&t[6]) {
                    let did = n(&d[0]);
                    let dm = exact(&d[1]);
                    let q = total * hm * dm;
                    if q == 0 {
                        continue;
                    }
                    let id = cohort_id + 1;
                    cohort_id += 3;
                    count += 1;
                    sum += q;
                    let dest = activities[label(did)];
                    if intra.contains(&(hid, did, purpose)) {
                        iq += q;
                        continue;
                    }
                    if home.0 == dest.0 || home.1 == dest.1 {
                        same += q;
                        continue;
                    }
                    let key = (home.0, dest.0);
                    *groups.entry(key).or_default() += q;
                    if expected_groups.contains(&key) {
                        found.entry(key).or_default().push(json!({"id":id,"origin":home.0,"destination":dest.0,"purpose":label(purpose),"mass_q":q,"outward":out,"home":back,"origin_access_s":home.2,"destination_access_s":dest.2,"intrazonal":false}));
                    }
                }
            }
            cohort_id += n(&h[2]);
        }
        assert_eq!(count, n(&sel["source_cohorts"]));
        assert_eq!(2 * sum, n(&sel["source_bus_q"]));
        assert_eq!(2 * iq, n(&sel["excluded_intrazonal_q"]));
        assert_eq!(2 * same, n(&sel["excluded_same_service_q"]));
        assert_eq!(6 * iq / 5, n(&sel["source_noncar_intra_q"]));
        assert_eq!(6 * sum / 5, n(&sel["source_noncar_q"]));
        assert_eq!(groups.len() as u64, n(&sel["eligible_group_count"]));
        let mut ranked: Vec<_> = groups.iter().collect();
        ranked.sort_by(|(a, q), (b, r)| r.min(&&(40 * Q)).cmp(q.min(&&(40 * Q))).then(a.cmp(b)));
        let mut sq = 0;
        for (p, (&od, &dq)) in pairs.iter().zip(ranked.into_iter().take(12)) {
            assert_eq!(od, (s(&p["od"][0]), s(&p["od"][1])));
            assert_eq!(dq, n(&p["demand_q"]));
            let mut v = found.remove(&od).unwrap();
            v.sort_by_key(|z| n(&z["id"]));
            let mut mass = 0;
            let mut take = vec![];
            for c in v {
                let q = n(&c["mass_q"]);
                if q <= 40 * Q - mass {
                    mass += q;
                    take.push(c)
                }
            }
            assert_eq!(mass, n(&p["selected_q"]));
            assert_eq!(take.len(), a(&p["selected"]).len());
            sq += mass;
            for (x, y) in take.iter().zip(a(&p["selected"])) {
                for k in [
                    "id",
                    "origin",
                    "destination",
                    "purpose",
                    "mass_q",
                    "outward",
                    "home",
                    "origin_access_s",
                    "destination_access_s",
                    "intrazonal",
                ] {
                    assert_eq!(x[k], y[k], "{name} cohort {k}");
                }
            }
            let d = take
                .iter()
                .map(|c| n(&c["outward"][1]) + n(&c["origin_access_s"]))
                .max()
                .unwrap();
            let e = (d + R + 5).max(
                take.iter()
                    .map(|c| {
                        n(&c["home"][1]).max(d + R + n(&c["destination_access_s"]) + dwell)
                            + n(&c["destination_access_s"])
                    })
                    .max()
                    .unwrap(),
            );
            assert_eq!((d, e), (n(&p["depart_s"]), n(&p["return_s"])));
            assert!(take.iter().all(|c| e + R + n(&c["origin_access_s"]) <= DAY));
            selected_count += take.len() as u64;
            pair_count += 1;
        }
        assert_eq!(sq, n(&sel["selected_q"]));
        let fa = &case["fixed"];
        let al = &case["aligned"];
        let mut fixed = fa["input"].clone();
        fixed["name"] = al["input"]["name"].clone();
        for (x, y) in fixed["trips"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(a(&al["input"]["trips"]))
        {
            x["depart"] = y["depart"].clone();
        }
        assert_eq!(fixed, al["input"]);
        let arc: BTreeMap<_, _> = a(&st["route_arcs"])
            .iter()
            .map(|x| (s(&x[0]), (s(&x[1]), s(&x[2]))))
            .collect();
        let turn: BTreeSet<_> = a(&st["allowed_turns"])
            .iter()
            .map(|x| (s(&x[0]), s(&x[1])))
            .collect();
        let road: BTreeMap<_, _> = a(&st["link_ids"])
            .iter()
            .zip(a(&st["groups"]))
            .enumerate()
            .map(|(i, (x, y))| (s(x), (i, y)))
            .collect();
        let corr: BTreeMap<_, _> = a(&st["corridors"]).iter().map(|v| (s(&v[0]), v)).collect();
        let corr_path: BTreeMap<_, _> = a(&st["corridor_routes"])
            .iter()
            .map(|v| (s(&v[0]), &v[1]))
            .collect();
        let costs: BTreeMap<_, _> = a(&st["route_costs"])
            .iter()
            .map(|x| (s(&x[0]), f(&x[1])))
            .collect();
        let mut case_totals = [0u64; 2];
        let mut max_ride = [0u64; 2];
        let mut avg_leg_time = [0f64; 2];
        let mut step_counts = [0u64; 2];
        for (j, arm) in [fa, al].into_iter().enumerate() {
            let x = &arm["input"];
            let out = &arm["outcome"];
            let p = &out["physical"];
            let trips = a(&x["trips"]);
            let runs = a(&p["runs"]);
            let people = a(&x["people"]);
            let ps = a(&p["people"]);
            let edges = a(&x["edges"]);
            let stops = a(&x["stops"]);
            let wl = &x["weighted"];
            assert_eq!(n(&wl["rank_per_m"]), Q);
            assert_eq!(n(&x["step"]), STEP);
            assert_eq!(n(&p["tick"]), DAY * HZ);
            let mut previous = None;
            for (i, e) in edges.iter().enumerate() {
                let id = s(&e["id"]);
                let (idx, row) = road[id];
                assert!(previous.is_none_or(|a| a < idx));
                previous = Some(idx);
                let (o, d) = arc[id];
                assert_eq!(s(&stops[n(&e["from"]) as usize]), o);
                assert_eq!(s(&stops[n(&e["to"]) as usize]), d);
                assert_eq!(n(&e["original_length_bits"]), f(&row[0]).to_bits());
                assert_eq!(n(&e["length_m"]), f(&row[0]).ceil() as u64);
                let r = road_law(row);
                let z = &wl["link_laws"][i];
                assert_eq!(r, [n(&z["f"]), n(&z["b"]), n(&z["c"]), n(&z["k"])]);
                laws += 1;
            }
            assert_eq!(trips.len(), 48);
            assert_eq!(runs.len(), 48);
            assert_eq!(people.len(), ps.len());
            let mut road_expected = vec![0u64; edges.len()];
            let mut want_boarded = vec![Vec::<usize>::new(); 48];
            for (i, t) in trips.iter().enumerate() {
                let z = &runs[i];
                let ids: Vec<_> = a(&t["path"])
                    .iter()
                    .map(|r| s(&edges[n(r) as usize]["id"]))
                    .collect();
                for ab in ids.windows(2) {
                    assert!(turn.contains(&(ab[0], ab[1])))
                }
                let (o, d) = (arc[ids[0]].0, arc[ids[ids.len() - 1]].1);
                assert_eq!(s(&stops[n(&t["from"]) as usize]), o);
                assert_eq!(s(&stops[n(&t["to"]) as usize]), d);
                assert_eq!(n(&wl["run_ranks"][i]), 12 * Q);
                assert_eq!(s(&z["status"]), "Done");
                assert_eq!(n(&z["delivered"]), 12 * Q);
                let depart = n(&z["actual_depart"]);
                let arrive = n(&z["actual_arrival"]);
                assert_eq!(depart, n(&t["depart"]));
                let lb = a(&t["path"])
                    .iter()
                    .map(|e| n(&wl["link_laws"][n(e) as usize]["f"]) * STEP)
                    .sum::<u64>();
                assert!(arrive - depart >= lb);
                for e in a(&t["path"]) {
                    road_expected[n(e) as usize] += 12 * Q;
                }
                if i < 24 {
                    let id = s(&t["id"]);
                    let c = corr[id];
                    assert_eq!(ids, a(corr_path[id]).iter().map(s).collect::<Vec<_>>());
                    assert_eq!(n(&t["depart"]), exact(&c[3]) * HZ);
                    assert_eq!(n(&t["seats_q"]), exact(&c[4]) * Q);
                    assert!(a(&z["boarded"]).is_empty());
                } else {
                    let g = &pairs[(i - 24) / 2];
                    let key = if i % 2 == 0 { "outward" } else { "home" };
                    assert_eq!(ids, a(&g[key]).iter().map(s).collect::<Vec<_>>());
                    let want = if j == 0 {
                        if i % 2 == 0 {
                            43200
                        } else {
                            75600
                        }
                    } else if i % 2 == 0 {
                        n(&g["depart_s"])
                    } else {
                        n(&g["return_s"])
                    };
                    assert_eq!(depart, want * HZ);
                    assert_eq!(n(&t["seats_q"]), 40 * Q);
                    let nominal = ids.iter().map(|id| costs[id]).sum::<f64>();
                    assert!((nominal - f(&g["nominal_cost_s"][i % 2])).abs() < 1e-10);
                    assert!(nominal <= R as f64);
                    assert!(arrive - depart <= R * HZ);
                    max_ride[j] = max_ride[j].max(arrive - depart);
                    if i % 2 == 1 {
                        assert_eq!(t["vehicle"], trips[i - 1]["vehicle"]);
                        assert!(depart >= n(&runs[i - 1]["actual_arrival"]) + 5 * HZ);
                    }
                }
                routes += 1;
            }
            for (i, z) in a(&p["road_totals"]).iter().enumerate() {
                assert_eq!([n(&z[0]), n(&z[1])], [road_expected[i]; 2]);
                assert!(a(&p["queues"][i]).is_empty() && a(&p["pending"][i]).is_empty());
            }
            let mut completion = 0;
            let mut chain = 0;
            let mut waiting = 0;
            let mut leg_duration = 0u128;
            let mut expected_events = BTreeSet::<(u64, String, usize, Option<usize>)>::new();
            for (i, z) in runs.iter().enumerate() {
                expected_events.insert((n(&z["actual_depart"]), "Dispatch".into(), i, None));
                expected_events.insert((n(&z["actual_arrival"]), "Arrive".into(), i, None));
            }
            let mut owner = 0;
            for (g, pair) in pairs.iter().enumerate() {
                for c in a(&pair["selected"]) {
                    let z = &people[owner];
                    let state = &ps[owner];
                    let q = n(&z["q"]);
                    assert_eq!(s(&z["id"]), format!("c{}", n(&c["id"])));
                    assert_eq!(q, n(&c["mass_q"]));
                    let ai = 24 + 2 * g;
                    let bi = ai + 1;
                    let access = n(&c["origin_access_s"]) * HZ;
                    let dest = n(&c["destination_access_s"]) * HZ;
                    let release = n(&c["outward"][1]) * HZ;
                    let home = n(&c["home"][1]) * HZ;
                    assert_eq!(
                        z["legs"][0],
                        json!({"rides":[ai],"release":release,"access_in":access,"access_out":dest,"dwell_before":0})
                    );
                    assert_eq!(
                        z["legs"][1],
                        json!({"rides":[bi],"release":home,"access_in":dest,"access_out":access,"dwell_before":dwell*HZ})
                    );
                    let mut actual = vec![];
                    let ready = release + access;
                    if ready <= n(&runs[ai]["actual_depart"]) {
                        let arrive = n(&runs[ai]["actual_arrival"]);
                        let complete = arrive + dest;
                        actual.push(complete);
                        want_boarded[ai].push(owner);
                        expected_events.insert((
                            n(&runs[ai]["actual_depart"]),
                            "Board".into(),
                            ai,
                            Some(owner),
                        ));
                        expected_events.insert((arrive, "Alight".into(), ai, Some(owner)));
                        expected_events.insert((complete, "LegComplete".into(), ai, Some(owner)));
                        leg_duration += (complete - release) as u128 * q as u128;
                        let back_ready = home.max(complete + dwell * HZ) + dest;
                        if back_ready <= n(&runs[bi]["actual_depart"]) {
                            let arrive = n(&runs[bi]["actual_arrival"]);
                            let end = arrive + access;
                            assert!(end <= DAY * HZ);
                            actual.push(end);
                            want_boarded[bi].push(owner);
                            expected_events.insert((
                                n(&runs[bi]["actual_depart"]),
                                "Board".into(),
                                bi,
                                Some(owner),
                            ));
                            expected_events.insert((arrive, "Alight".into(), bi, Some(owner)));
                            expected_events.insert((end, "LegComplete".into(), bi, Some(owner)));
                            leg_duration += (end - home) as u128 * q as u128;
                        }
                    }
                    assert_eq!(state["completed"], json!(actual));
                    completion += actual.len() as u64 * q;
                    if actual.len() == 2 {
                        chain += q;
                        assert_eq!(state["phase"], "Done");
                    } else {
                        waiting += q;
                        assert!(state["phase"].get("Waiting").is_some());
                    }
                    owner += 1;
                    legs += 2;
                }
            }
            assert_eq!(owner, people.len());
            for (i, z) in runs.iter().enumerate() {
                assert_eq!(z["boarded"], json!(want_boarded[i]));
                let boarded = want_boarded[i]
                    .iter()
                    .map(|&o| n(&people[o]["q"]))
                    .sum::<u64>();
                assert!(boarded <= n(&trips[i]["seats_q"]));
            }
            let mut last = 0;
            for e in a(&p["events"]) {
                let t = n(&e["tick"]);
                assert!(t >= last);
                last = t;
                assert!(expected_events.remove(&(
                    t,
                    s(&e["kind"]).to_owned(),
                    n(&e["run"]) as usize,
                    e["owner"].as_u64().map(|x| x as usize)
                )));
                events += 1;
            }
            assert!(expected_events.is_empty());
            assert_eq!(completion, n(&p["bus"]["completed_leg_q"]));
            assert_eq!(chain, n(&p["bus"]["completed_chain_q"]));
            assert_eq!(waiting, n(&p["bus"]["waiting_q"]));
            let r = &arm["summary"];
            assert_eq!(completion, n(&r["completed_leg_q"]));
            assert_eq!(chain, n(&r["complete_chain_q"]));
            assert_eq!(
                n(&r["source_bus_q"]) - completion,
                n(&r["source_incomplete_leg_q"])
            );
            assert_eq!(2 * sq - completion, n(&r["selected_incomplete_leg_q"]));
            assert_eq!(2 * sum - 2 * sq, n(&r["unselected_leg_q"]));
            assert_eq!(
                n(&out["executed_steps"]) + n(&out["skipped_steps"]),
                DAY * HZ / STEP
            );
            assert_eq!(n(&out["logical_steps"]), DAY * HZ / STEP);
            case_totals[j] = completion;
            pooled[j] += completion;
            step_counts[j] = n(&out["executed_steps"]);
            avg_leg_time[j] = if completion > 0 {
                leg_duration as f64 / completion as f64 / HZ as f64
            } else {
                0.
            };
        }
        let mut common_q = 0u64;
        let mut common_elapsed = [0u128; 2];
        for (i, z) in a(&fa["input"]["people"]).iter().enumerate() {
            let p0 = a(&fa["outcome"]["physical"]["people"][i]["completed"]);
            let p1 = a(&al["outcome"]["physical"]["people"][i]["completed"]);
            let q = n(&z["q"]);
            for k in 0..p0.len().min(p1.len()) {
                let rel = n(&z["legs"][k]["release"]);
                common_q += q;
                common_elapsed[0] += (n(&p0[k]) - rel) as u128 * q as u128;
                common_elapsed[1] += (n(&p1[k]) - rel) as u128 * q as u128;
            }
        }
        let common_means = common_elapsed.map(|e| {
            if common_q == 0 {
                None
            } else {
                Some(e as f64 / common_q as f64 / HZ as f64)
            }
        });
        total_cohorts += count;
        source_q += 2 * sum;
        source_group_count += groups.len();
        total_selected += 2 * sq;
        output.push(json!({"case":name,"matched_completed_q":common_q,"matched_elapsed_s":common_means,"source_q":2*sum,"selected_leg_q":2*sq,"completed_q_fixed":case_totals[0],"completed_q_aligned":case_totals[1],"delta_q":case_totals[1] as i128-case_totals[0] as i128,
 "completed_person_leg_fixed":case_totals[0] as f64/Q as f64,"completed_person_leg_aligned":case_totals[1] as f64/Q as f64,
 "weighted_elapsed_since_latest_release_s_fixed":avg_leg_time[0],"weighted_elapsed_since_latest_release_s_aligned":avg_leg_time[1],"max_added_ride_s_fixed":max_ride[0] as f64/HZ as f64,"max_added_ride_s_aligned":max_ride[1] as f64/HZ as f64,"executed_steps_fixed":step_counts[0],"executed_steps_aligned":step_counts[1]}));
    }
    println!(
        "{}",
        json!({"scope":"independent factorized source/selection, exact rational law projection, legal paths, terminal rank and complete manifest-event reconstruction; not independent traffic dynamics or empirical city","source_cohorts":total_cohorts,"eligible_od_groups":source_group_count,"selected_pairs":pair_count,"selected_cohorts":selected_count,"planned_legs_checked":legs,"events_checked":events,"paths_checked":routes,"rank_laws_checked":laws,"total_bus_q":source_q,"selected_leg_q":total_selected,"pooled_completed_q_fixed":pooled[0],"pooled_completed_q_aligned":pooled[1],"pooled_person_leg_fixed":pooled[0] as f64/Q as f64,"pooled_person_leg_aligned":pooled[1] as f64/Q as f64,"cases":output})
    );
}
