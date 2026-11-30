//! Independent terminal event and exact readiness-clock audit (no MetroFlow imports).
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};
const HZ: u64 = 32;
const Q: u64 = 16_000_000_000;
fn a(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn n(v: &Value) -> u64 {
    v.as_u64().unwrap()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let m: Value = serde_json::from_slice(&fs::read(&args[1]).unwrap()).unwrap();
    let parent: Value = serde_json::from_slice(&fs::read(&args[2]).unwrap()).unwrap();
    let mut guards = 0;
    let mut events = 0;
    let mut rides = 0;
    let mut completed = 0;
    let mut owners = 0;
    let mut paths = 0;
    let mut rows = vec![];
    for row in a(&m["cases"]) {
        let case = s(&row["case"]);
        let stress = row["stress"].as_bool().unwrap();
        let old = a(&parent["cases"])
            .iter()
            .find(|r| r["case"] == case)
            .unwrap();
        assert_eq!(row["registry"], old["registry"]);
        let x = &row["fixed"]["input"];
        let y = &row["causal"]["input"];
        let mut xx = x.clone();
        xx["name"] = y["name"].clone();
        assert_eq!(&xx, y);
        let mut xx = x.clone();
        xx["name"] = old["shared"]["input"]["name"].clone();
        xx["incidents"] = old["shared"]["input"]["incidents"].clone();
        assert_eq!(xx, old["shared"]["input"]);
        if !stress {
            assert_eq!(
                row["fixed"]["outcome"]["physical"],
                old["shared"]["outcome"]["physical"]
            );
        } else {
            let k = a(&row["registry"]["lines"])
                .iter()
                .position(|l| a(&l["route"]["out"]).len() == 2)
                .unwrap();
            let r = a(&x["trips"])
                .iter()
                .find(|r| s(&r["id"]) == format!("shared-{k}-out-0"))
                .unwrap();
            assert_eq!(
                x["incidents"],
                json!([{"edge":r["path"][0],"from":0,"until":n(&r["depart"])+2400*HZ}])
            );
        }
        let mut totals = [0u64; 2];
        let mut observed: [Vec<Vec<u64>>; 2] = [vec![], vec![]];
        for (j, key) in ["fixed", "causal"].iter().enumerate() {
            let arm = &row[*key];
            let p = &arm["outcome"]["physical"];
            let x = &arm["input"];
            let ts = a(&x["trips"]);
            let rs = a(&p["runs"]);
            let ps = a(&x["people"]);
            let st = a(&p["people"]);
            let step = n(&x["step"]);
            let mut ev = BTreeSet::new();
            let mut board = vec![vec![]; ts.len()];
            let mut road = vec![0u64; a(&x["edges"]).len()];
            let mut reserve = vec![0u64; ts.len()];
            let mut assignments = vec![vec![]; ts.len()];
            for (i, o) in ps.iter().enumerate() {
                for (l, leg) in a(&o["legs"]).iter().enumerate() {
                    for (k, r) in a(&leg["rides"]).iter().enumerate() {
                        let r = n(r) as usize;
                        reserve[r] += n(&o["q"]);
                        assignments[r].push((i, l, k));
                    }
                }
            }
            for (i, t) in ts.iter().enumerate() {
                let r = &rs[i];
                assert!(reserve[i] <= n(&t["seats_q"]));
                assert_eq!(n(&x["weighted"]["run_ranks"][i]), 12 * Q);
                match s(&r["status"]) {
                    "Done" => {
                        let d = n(&r["actual_depart"]);
                        let e = n(&r["actual_arrival"]);
                        assert!(e > d && d % step == 0);
                        assert_eq!(n(&r["delivered"]), 12 * Q);
                        if i < 24 || j == 0 {
                            assert_eq!(d, n(&t["depart"]));
                        }
                        ev.insert((d, "Dispatch".to_string(), i, None));
                        ev.insert((e, "Arrive".to_string(), i, None));
                        for r in a(&t["path"]) {
                            road[n(r) as usize] += 12 * Q;
                        }
                        paths += 1;
                    }
                    "Cancelled" => {
                        assert!(j == 0 && stress && i >= 24);
                        assert!(r["actual_depart"].is_null() && r["actual_arrival"].is_null());
                        ev.insert((n(&t["depart"]), "Cancelled".into(), i, None));
                    }
                    z => panic!("unexpected final status {z}"),
                }
            }
            for (i, z) in a(&p["road_totals"]).iter().enumerate() {
                assert_eq!(z, &json!([road[i], road[i]]));
            }
            for (i, o) in ps.iter().enumerate() {
                let q = n(&o["q"]);
                let mut prev = 0;
                let mut done = vec![];
                'leg: for (l, leg) in a(&o["legs"]).iter().enumerate() {
                    let mut ready = if l == 0 {
                        n(&leg["release"]) + n(&leg["access_in"])
                    } else {
                        n(&leg["release"]).max(prev + n(&leg["dwell_before"]))
                            + n(&leg["access_in"])
                    };
                    let mut last = 0;
                    for r in a(&leg["rides"]) {
                        let r = n(r) as usize;
                        let z = &rs[r];
                        let Some(d) = z["actual_depart"].as_u64() else {
                            break 'leg;
                        };
                        if d < ready {
                            break 'leg;
                        }
                        let e = n(&z["actual_arrival"]);
                        board[r].push(i);
                        ev.insert((d, "Board".into(), r, Some(i)));
                        ev.insert((e, "Alight".into(), r, Some(i)));
                        ready = e + 5 * HZ;
                        prev = e;
                        last = r;
                        rides += 1;
                    }
                    prev += n(&leg["access_out"]);
                    assert!(prev <= n(&x["horizon"]));
                    done.push(prev);
                    ev.insert((prev, "LegComplete".into(), last, Some(i)));
                    completed += 1;
                }
                assert_eq!(st[i]["completed"], json!(done));
                totals[j] += q * done.len() as u64;
                observed[j].push(done);
                owners += 1;
            }
            for (i, r) in rs.iter().enumerate() {
                assert_eq!(r["boarded"], json!(board[i]));
                let mass = board[i].iter().map(|&o| n(&ps[o]["q"])).sum::<u64>();
                assert!(mass <= reserve[i]);
            }
            if j == 1 {
                let mut lines = BTreeMap::<u64, Vec<usize>>::new();
                for (i, t) in ts.iter().enumerate().skip(24) {
                    lines.entry(n(&t["vehicle"])).or_default().push(i);
                }
                for line in lines.values_mut() {
                    line.sort_by_key(|&r| n(&ts[r]["depart"]));
                    let mut vehicle = 0;
                    for &r in line.iter() {
                        let mut t = vehicle;
                        for &(i, l, k) in &assignments[r] {
                            let leg = &ps[i]["legs"][l];
                            let ready = if k > 0 {
                                let prev = n(&leg["rides"][k - 1]) as usize;
                                n(&rs[prev]["actual_arrival"]) + 5 * HZ
                            } else if l == 0 {
                                n(&leg["release"]) + n(&leg["access_in"])
                            } else {
                                n(&leg["release"])
                                    .max(observed[j][i][l - 1] + n(&leg["dwell_before"]))
                                    + n(&leg["access_in"])
                            };
                            t = t.max(ready);
                        }
                        assert_eq!(
                            n(&rs[r]["actual_depart"]),
                            t.div_ceil(step) * step,
                            "{case} {stress} run {r}"
                        );
                        assert_eq!(a(&rs[r]["boarded"]).len(), assignments[r].len());
                        vehicle = n(&rs[r]["actual_arrival"]) + 5 * HZ;
                        guards += 1;
                    }
                }
            }
            let mut last = 0;
            for e in a(&p["events"]) {
                let t = n(&e["tick"]);
                assert!(t >= last);
                last = t;
                assert!(ev.remove(&(
                    t,
                    s(&e["kind"]).to_string(),
                    n(&e["run"]) as usize,
                    e["owner"].as_u64().map(|x| x as usize)
                )));
                events += 1;
            }
            assert!(ev.is_empty());
            assert_eq!(totals[j], n(&arm["summary"]["completed_leg_q"]));
            assert_eq!(
                n(&arm["summary"]["source_incomplete_leg_q"]),
                n(&row["registry"]["source_bus_q"]) - totals[j]
            );
        }
        let mut matched = 0;
        let mut only = [0u64; 2];
        let mut elapsed = [0u128; 2];
        let mut trunc = [0u128; 2];
        let mut count = 0;
        for (i, p) in a(&x["people"]).iter().enumerate() {
            let q = n(&p["q"]);
            for (k, l) in a(&p["legs"]).iter().enumerate() {
                let z = [
                    observed[0][i].get(k).copied(),
                    observed[1][i].get(k).copied(),
                ];
                let r = n(&l["release"]);
                count += q;
                for j in 0..2 {
                    trunc[j] += (z[j].unwrap_or(n(&x["horizon"])) - r) as u128 * q as u128;
                }
                match z {
                    [Some(a), Some(b)] => {
                        matched += q;
                        elapsed[0] += (a - r) as u128 * q as u128;
                        elapsed[1] += (b - r) as u128 * q as u128;
                    }
                    [Some(_), None] => only[0] += q,
                    [None, Some(_)] => only[1] += q,
                    _ => {}
                }
            }
        }
        let z = &row["comparison"];
        assert_eq!(n(&z["matched_completed_q"]), matched);
        assert_eq!([n(&z["only_fixed_q"]), n(&z["only_causal_q"])], only);
        assert_eq!(n(&z["selected_leg_q"]), count);
        let mean = elapsed.map(|x| x as f64 / matched as f64 / HZ as f64);
        let tr = trunc.map(|x| x as f64 / count as f64 / HZ as f64);
        for j in 0..2 {
            assert!((mean[j] - z["matched_elapsed_s"][j].as_f64().unwrap()).abs() < 1e-9);
            assert!((tr[j] - z["selected_truncated_elapsed_s"][j].as_f64().unwrap()).abs() < 1e-9);
        }
        rows.push(json!({"case":case,"stress":stress,"completed_q":totals,"matched_q":matched,"only_q":only,"matched_elapsed_s":mean,"truncated_s":tr}));
    }
    println!(
        "{}",
        json!({"scope":"same frozen source itinerary and raw terminal receipts; exact actual-clock causal guard, seat/ride/event/road rank reconstruction; not independent road dynamics","causal_guard_checks":guards,"owner_arm_records":owners,"completed_legs":completed,"ride_segments":rides,"events":events,"completed_run_paths":paths,"cases":rows})
    );
}
