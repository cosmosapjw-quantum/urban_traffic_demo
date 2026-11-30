//! Independent source and terminal manifest audit. No traffic crate imports.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
const Q: u64 = 16_000_000_000;
const HZ: u64 = 32;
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
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn main() {
    let arg: Vec<_> = std::env::args().collect();
    let root = Path::new(&arg[1]);
    let v: Value = serde_json::from_slice(&fs::read(&arg[2]).unwrap()).unwrap();
    let mut nc = 0u64;
    let mut ecount = 0;
    let mut routes = 0;
    let mut owners = 0;
    let mut legs = 0;
    let mut ride_count = 0;
    let mut line_count = 0;
    let mut split_count = 0;
    let mut source = 0;
    let mut pooled = [0u64; 2];
    let mut result = vec![];
    for c in a(&v["cases"]) {
        let name = s(&c["case"]);
        let reg = &c["registry"];
        let reference = &c["reference_selection"];
        let raw = fs::read(root.join(format!(
            "artifacts/akm3_k11_original_preflight_20261130/manifests/{name}.dt10.json"
        )))
        .unwrap();
        assert_eq!(hash(&raw), s(&reg["source_sha256"]));
        let m: Value = serde_json::from_slice(&raw).unwrap();
        let cal = &m["calendar"];
        let st = &m["static"];
        let label = |i: u64| s(&cal["labels"][i as usize]);
        let activities: BTreeMap<_, _> = a(&st["activities"])
            .iter()
            .map(|x| {
                let mx = a(&x[5])
                    .iter()
                    .map(|z| z[0].as_f64().unwrap())
                    .fold(x[6].as_f64().unwrap(), f64::max);
                (s(&x[0]), (s(&x[1]), s(&x[3]), mx.ceil() as u64))
            })
            .collect();
        let service: BTreeMap<_, _> = activities
            .values()
            .map(|(block, node, _)| (*block, *node))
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
        let mut ids = BTreeSet::new();
        for l in a(&reg["lines"]) {
            for o in a(&l["owners"]) {
                assert!(ids.insert(n(&o["cohort"]["id"])));
            }
        }
        for l in a(&reference["pairs"]) {
            for o in a(&l["selected"]) {
                ids.insert(n(&o["id"]));
            }
        }
        let mut found = BTreeMap::new();
        let (mut count, mut total, mut cohort_id) = (0u64, 0u64, 0u64);
        for h in a(&cal["homes"]) {
            let hid = n(&h[0]);
            let hm = exact(&h[1]);
            let home = activities[label(hid)];
            for t in a(&cal["targets"]) {
                let purpose = n(&t[0]);
                let out = win(n(&t[1]));
                let back = win(n(&t[2]));
                let q0 = exact(&t[3]);
                for d in a(&t[6]) {
                    let did = n(&d[0]);
                    let q = q0 * hm * exact(&d[1]);
                    if q == 0 {
                        continue;
                    }
                    let id = cohort_id + 1;
                    cohort_id += 3;
                    count += 1;
                    total += q;
                    if ids.contains(&id) {
                        let dest = activities[label(did)];
                        assert!(!intra.contains(&(hid, did, purpose)));
                        found.insert(id,json!({"origin":home.0,"destination":dest.0,"mass_q":q,"purpose":label(purpose),"outward":out,"home":back,"origin_access_s":home.2,"destination_access_s":dest.2}));
                    }
                }
            }
            cohort_id += n(&h[2]);
        }
        assert_eq!(count, n(&reg["source_cohorts"]));
        assert_eq!(2 * total, n(&reg["source_bus_q"]));
        assert_eq!(found.len(), ids.len());
        nc += count;
        source += 2 * total;
        let arc: BTreeMap<_, _> = a(&st["route_arcs"])
            .iter()
            .map(|x| (s(&x[0]), (s(&x[1]), s(&x[2]))))
            .collect();
        let turn: BTreeSet<_> = a(&st["allowed_turns"])
            .iter()
            .map(|x| (s(&x[0]), s(&x[1])))
            .collect();
        let dwell = exact(&cal["config"][3]);
        let mut checked = BTreeSet::new();
        let mut planned_q = 0u64;
        let mut segment_runs = 0usize;
        for line in a(&reg["lines"]) {
            let r = &line["route"];
            let seed = n(&r["seed"]) as usize;
            assert!(checked.insert(seed));
            let old = &reference["pairs"][seed];
            let stops = a(&r["stops"]);
            let mm = stops.len() - 1;
            assert!((1..=2).contains(&mm));
            let sigma = 3600 / mm as u64 + 5;
            let allowance = 3600 / mm as u64;
            segment_runs += 2 * mm;
            line_count += 1;
            if mm == 2 {
                split_count += 1;
            }
            let mut load = vec![0u64; mm];
            let mut mass = 0u64;
            for (key, prior, rev) in [("out", "outward", false), ("back", "home", true)] {
                let seg = a(&r[key]);
                assert_eq!(seg.len(), mm);
                assert_eq!(
                    seg.iter().flat_map(a).collect::<Vec<_>>(),
                    a(&old[prior]).iter().collect::<Vec<_>>()
                );
                for (k, p) in seg.iter().enumerate() {
                    let path = a(p);
                    let start = if rev { mm - k } else { k };
                    let end = if rev { mm - k - 1 } else { k + 1 };
                    assert_eq!(arc[s(&path[0])].0, s(&stops[start]));
                    assert_eq!(arc[s(path.last().unwrap())].1, s(&stops[end]));
                    for ab in path.windows(2) {
                        assert!(turn.contains(&(s(&ab[0]), s(&ab[1]))));
                    }
                }
            }
            let mut d = 0i128;
            for o in a(&line["owners"]) {
                let co = &o["cohort"];
                let id = n(&co["id"]);
                let z = &found[&id];
                for k in [
                    "origin",
                    "destination",
                    "mass_q",
                    "purpose",
                    "outward",
                    "home",
                    "origin_access_s",
                    "destination_access_s",
                ] {
                    assert_eq!(co[k], z[k]);
                }
                let i = n(&o["i"]) as usize;
                let j = n(&o["j"]) as usize;
                assert!(i < j && j <= mm);
                assert_eq!(service[s(&co["origin"])], s(&stops[i]));
                assert_eq!(service[s(&co["destination"])], s(&stops[j]));
                let q = n(&co["mass_q"]);
                mass += q;
                for x in &mut load[i..j] {
                    *x += q;
                }
                d = d.max(
                    n(&co["outward"][1]) as i128 + n(&co["origin_access_s"]) as i128
                        - i as i128 * sigma as i128,
                );
            }
            assert_eq!(n(&line["d"]), d as u64);
            let d = d as u64;
            let mut e = (d + mm as u64 * sigma) as i128;
            for o in a(&line["owners"]) {
                let i = n(&o["i"]);
                let j = n(&o["j"]);
                let co = &o["cohort"];
                let b = n(&co["destination_access_s"]);
                let aa = n(&co["origin_access_s"]);
                let t = n(&co["home"][1]).max(d + (j - 1) * sigma + allowance + b + dwell) + b;
                e = e.max(t as i128 - (mm as u64 - j) as i128 * sigma as i128);
                assert!(n(&line["e"]) + (mm as u64 - i - 1) * sigma + allowance + aa <= 86400);
            }
            assert_eq!(n(&line["e"]), e as u64);
            assert!(e as u64 + (mm as u64 - 1) * sigma + allowance <= 86400);
            assert!(load.iter().all(|&q| q <= 40 * Q));
            assert_eq!(json!(load), line["load_q"]);
            assert_eq!(mass, n(&line["selected_q"]));
            planned_q += mass;
        }
        assert_eq!(planned_q, n(&reg["selected_q"]));
        assert_eq!(segment_runs, n(&reg["added_runs"]) as usize);
        assert!(segment_runs <= 24);
        assert!(a(&reg["lines"]).len() <= 12);
        assert_eq!(c["direct"]["input"]["edges"], c["shared"]["input"]["edges"]);
        let mut vals = [0u64; 2];
        let mut matched = BTreeMap::<String, (u64, Vec<u64>)>::new();
        let mut common = 0u64;
        let mut common_elapsed = [0u128; 2];
        for (k, arm) in ["direct", "shared"].iter().enumerate() {
            let arm = &c[*arm];
            let x = &arm["input"];
            let p = &arm["outcome"]["physical"];
            let people = a(&x["people"]);
            let trips = a(&x["trips"]);
            let runs = a(&p["runs"]);
            let ps = a(&p["people"]);
            let edges = a(&x["edges"]);
            let stops = a(&x["stops"]);
            let mut board = vec![Vec::<usize>::new(); trips.len()];
            let mut rd = vec![0u64; edges.len()];
            let mut events = BTreeSet::new();
            let mut last_vehicle = BTreeMap::<u64, (u64, u64)>::new();
            let mut order: Vec<_> = (0..trips.len()).collect();
            order.sort_by_key(|&i| n(&trips[i]["depart"]));
            for i in order {
                let t = &trips[i];
                let z = &runs[i];
                assert_eq!(z["status"], "Done");
                let rank = n(&x["weighted"]["run_ranks"][i]);
                assert_eq!(rank, 12 * Q);
                assert_eq!(rank, n(&z["delivered"]));
                let dep = n(&z["actual_depart"]);
                let arr = n(&z["actual_arrival"]);
                assert_eq!(dep, n(&t["depart"]));
                assert!(arr >= dep);
                let vv = n(&t["vehicle"]);
                if let Some((end, at)) = last_vehicle.insert(vv, (arr, n(&t["to"]))) {
                    assert!(dep >= end + 5 * HZ);
                    assert_eq!(at, n(&t["from"]));
                }
                let path = a(&t["path"]);
                let names: Vec<_> = path
                    .iter()
                    .map(|r| s(&edges[n(r) as usize]["id"]))
                    .collect();
                for ab in names.windows(2) {
                    assert!(turn.contains(&(ab[0], ab[1])));
                }
                assert_eq!(arc[names[0]].0, s(&stops[n(&t["from"]) as usize]));
                assert_eq!(
                    arc[names[names.len() - 1]].1,
                    s(&stops[n(&t["to"]) as usize])
                );
                for e in path {
                    rd[n(e) as usize] += rank;
                }
                events.insert((dep, "Dispatch".to_string(), i, None));
                events.insert((arr, "Arrive".to_string(), i, None));
                routes += 1;
            }
            let mut seen = BTreeSet::new();
            let mut sumq = 0;
            for (i, owner) in people.iter().enumerate() {
                let id = s(&owner["id"])
                    .strip_prefix("c")
                    .unwrap()
                    .parse::<u64>()
                    .unwrap();
                assert!(seen.insert(id));
                let co = &found[&id];
                let q = n(&owner["q"]);
                assert_eq!(q, n(&co["mass_q"]));
                let ls = a(&owner["legs"]);
                assert_eq!(ls.len(), 2);
                let mut prev = 0;
                let mut done = vec![];
                let mut elapsed = vec![];
                for (j, l) in ls.iter().enumerate() {
                    let (release, ac, eg) = if j == 0 {
                        (
                            n(&co["outward"][1]),
                            n(&co["origin_access_s"]),
                            n(&co["destination_access_s"]),
                        )
                    } else {
                        (
                            n(&co["home"][1]),
                            n(&co["destination_access_s"]),
                            n(&co["origin_access_s"]),
                        )
                    };
                    assert_eq!(l["release"], release * HZ);
                    assert_eq!(l["access_in"], ac * HZ);
                    assert_eq!(l["access_out"], eg * HZ);
                    let mut ready = if j == 0 {
                        release * HZ + ac * HZ
                    } else {
                        (release * HZ).max(prev + dwell * HZ) + ac * HZ
                    };
                    let rs = a(&l["rides"]);
                    let start = n(&rs[0]) as usize;
                    let end = n(rs.last().unwrap()) as usize;
                    let o = if j == 0 { "origin" } else { "destination" };
                    let d = if j == 0 { "destination" } else { "origin" };
                    assert_eq!(
                        s(&stops[n(&trips[start]["from"]) as usize]),
                        service[s(&co[o])]
                    );
                    assert_eq!(s(&stops[n(&trips[end]["to"]) as usize]), service[s(&co[d])]);
                    for ride in rs {
                        let r = n(ride) as usize;
                        let z = &runs[r];
                        let dep = n(&z["actual_depart"]);
                        let arr = n(&z["actual_arrival"]);
                        assert!(dep >= ready);
                        board[r].push(i);
                        events.insert((dep, "Board".into(), r, Some(i)));
                        events.insert((arr, "Alight".into(), r, Some(i)));
                        ready = arr + 5 * HZ;
                        prev = arr;
                        ride_count += 1;
                    }
                    prev += eg * HZ;
                    assert!(prev <= 86400 * HZ);
                    done.push(prev);
                    elapsed.push(prev - release * HZ);
                    events.insert((prev, "LegComplete".into(), end, Some(i)));
                    legs += 1;
                }
                assert_eq!(ps[i]["completed"], json!(done));
                assert_eq!(ps[i]["phase"], "Done");
                let id = s(&owner["id"]).to_owned();
                if k == 0 {
                    matched.insert(id, (q, elapsed));
                } else if let Some((qq, t)) = matched.get(&id) {
                    assert_eq!(q, *qq);
                    common += 2 * q;
                    for j in 0..2 {
                        common_elapsed[0] += q as u128 * t[j] as u128;
                        common_elapsed[1] += q as u128 * elapsed[j] as u128;
                    }
                }
                sumq += q;
                owners += 1;
            }
            for (i, r) in runs.iter().enumerate() {
                assert_eq!(r["boarded"], json!(board[i]));
                let q = board[i].iter().map(|&j| n(&people[j]["q"])).sum::<u64>();
                assert!(q <= n(&trips[i]["seats_q"]));
            }
            for (i, z) in a(&p["road_totals"]).iter().enumerate() {
                assert_eq!(z, &json!([rd[i], rd[i]]));
                assert!(a(&p["queues"][i]).is_empty() && a(&p["pending"][i]).is_empty());
            }
            let mut last = 0;
            for e in a(&p["events"]) {
                let t = n(&e["tick"]);
                assert!(t >= last);
                last = t;
                assert!(events.remove(&(
                    t,
                    s(&e["kind"]).to_owned(),
                    n(&e["run"]) as usize,
                    e["owner"].as_u64().map(|x| x as usize)
                )));
                ecount += 1;
            }
            assert!(events.is_empty());
            let r = &arm["summary"];
            assert_eq!(n(&r["completed_leg_q"]), 2 * sumq);
            assert_eq!(n(&r["source_incomplete_leg_q"]), 2 * total - 2 * sumq);
            assert_eq!(n(&r["bus"]["completed_chain_q"]), sumq);
            vals[k] = 2 * sumq;
            pooled[k] += 2 * sumq;
        }
        result.push(json!({"case":name,"direct_completed_q":vals[0],"shared_completed_q":vals[1],"matched_completed_q":common,"matched_mean_elapsed_s":common_elapsed.map(|x|if common>0{Some(x as f64/common as f64/HZ as f64)}else{None})}));
    }
    println!(
        "{}",
        json!({"scope":"independent registered factorized source membership and mass, selected schedule/interval loads, original legal path concatenation, all bus-only actual vehicle clocks/seat/manifest events and terminal road rank. Not greedy optimum proof or independent road dynamics.","source_cohorts":nc,"source_bus_q":source,"selected_lines":line_count,"split_lines":split_count,"owner_arm_records":owners,"completed_legs_checked":legs,"ride_segments_checked":ride_count,"events_checked":ecount,"routes_checked":routes,"pooled_direct_q":pooled[0],"pooled_shared_q":pooled[1],"cases":result})
    );
}
