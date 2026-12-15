// Independent E5 ledger and projection check. No MetroFlow imports.
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
const HZ: u64 = 32;
const DAY: u64 = 86400 * HZ;
const Q: u64 = 16000000000;
fn a(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn n(v: &Value) -> u64 {
    v.as_u64().unwrap()
}
fn s(v: &Value) -> &str {
    v.as_str().unwrap()
}
fn dest(id: usize, h: usize) -> usize {
    let side = if id / 16 % 2 == 0 { 1 - h / 8 } else { h / 8 };
    side * 8 + (h % 8 + 1 + id / 32 % 7) % 8
}
fn purpose_mode(id: usize, pop: usize) -> (usize, &'static str) {
    let mut start = 0;
    let mut buses = 0;
    for (i, p) in [pop * 40 / 100, pop * 5 / 100, pop * 15 / 100]
        .into_iter()
        .enumerate()
    {
        let car = p * 60 / 100;
        let bus = if i == 2 {
            pop * 15 / 100 - buses
        } else {
            p * 25 / 100
        };
        buses += bus;
        if id < start + p {
            let x = id - start;
            return (
                i,
                if x < car {
                    "Car"
                } else if x < car + bus {
                    "Bus"
                } else {
                    "Walk"
                },
            );
        }
        start += p;
    }
    (3, "Stationary")
}
fn windows(p: usize) -> [(u64, u64); 2] {
    match p {
        0 => [(25200, 32400), (61200, 68400)],
        1 => [(28800, 32400), (54000, 57600)],
        2 => [(36000, 39600), (46800, 50400)],
        _ => panic!(),
    }
}
fn nominal(id: usize, win: (u64, u64), leg: usize) -> u64 {
    (win.0 + (id as u64 * 2654435761 + (leg as u64 + 1) * 104729) % (win.1 - win.0)) * HZ
}
fn norm(x: &Value) -> Value {
    let mut y = x["arm"].clone();
    for e in y["epochs"].as_array_mut().unwrap() {
        e["executed_steps"] = json!(0);
        e["skipped_steps"] = json!(0);
    }
    y
}
fn route(h: usize, d: usize, v: usize) -> Vec<usize> {
    let mut p = vec![2 * h];
    if h / 8 != d / 8 {
        p.push(32 + h / 8 + if (v / 16 + v) % 2 == 0 { 2 } else { 0 });
    }
    p.push(2 * d + 1);
    p
}
fn read(p: &Path) -> Value {
    serde_json::from_slice(&fs::read(p).unwrap()).unwrap()
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let raw = Path::new(&args[1]);
    let manifest = read(Path::new(&args[2]));
    let freight_source = a(&manifest["calendar"]["freight"])
        .iter()
        .map(|r| {
            (
                s(&r[0]).to_owned(),
                (r[2].as_f64().unwrap() * 1000.).round() as u64,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(freight_source.len(), 234);
    assert_eq!(freight_source.iter().map(|x| x.1).sum::<u64>(), 1000000);
    let mut output = vec![];
    let mut checked = [0u64; 5];
    let mut topology = None;
    for pop in [1000usize, 10000, 30000, 100000] {
        let jump = read(&raw.join(format!("n{pop}_jump_r1.json")));
        let full = read(&raw.join(format!("n{pop}_full_r1.json")));
        assert_eq!(norm(&jump), norm(&full));
        assert_eq!(jump["semantic_epoch_sha256"], full["semantic_epoch_sha256"]);
        for day in 0..3 {
            assert_eq!(
                jump["profiles"][day]["source"],
                full["profiles"][day]["source"]
            );
        }
        let mut extra = BTreeSet::<usize>::new();
        let mut order = vec![];
        let mut cap = [0usize; 16];
        let quota = pop.div_ceil(1600);
        let base = a(&jump["arm"]["epochs"][0]["rows"]);
        let mut day_out = vec![];
        let mut projection = BTreeMap::<(usize, String, usize), Vec<u64>>::new();
        let (mut bus_sum, mut bus_max, mut bus_legs) = (0u64, 0u64, 0u64);
        for day in 0..3 {
            let e = &jump["arm"]["epochs"][day];
            let p = &jump["profiles"][day];
            let src = &p["source"];
            let runs = a(&src["run_rows"]);
            let owners = a(&src["road_owners"]);
            let freight = a(&src["freight"]);
            let vehicles = a(&src["vehicles"]);
            let edges = a(&src["edges"]);
            assert_eq!(edges.len(), 36);
            assert_eq!(a(&src["stops"]).len(), 18);
            if let Some(old) = &topology {
                assert_eq!(&e["topology_sha256"], old);
            } else {
                topology = Some(e["topology_sha256"].clone());
            }
            for i in 0..36 {
                let (from, to, len) = if i < 32 {
                    let d = i / 2;
                    if i % 2 == 0 {
                        (d, 16 + d / 8, 100)
                    } else {
                        (16 + d / 8, d, 100)
                    }
                } else {
                    let j = i % 2;
                    (16 + j, 17 - j, if i < 34 { 300 } else { 400 })
                };
                assert_eq!(
                    [
                        n(&edges[i]["from"]),
                        n(&edges[i]["to"]),
                        n(&edges[i]["length_m"])
                    ],
                    [from as u64, to as u64, len]
                );
            }
            let incident = a(&src["incidents"]);
            assert_eq!(incident.len(), 4);
            for (i, r) in incident.iter().enumerate() {
                assert_eq!(n(&r["edge"]), 32 + (i / 2) as u64);
                let st = if i % 2 == 0 { 8 * 3600 } else { 17 * 3600 };
                assert_eq!(n(&r["from"]), st * HZ);
                assert_eq!(n(&r["until"]), (st + 3600) * HZ);
            }
            assert_eq!(n(&e["day"]), day as u64);
            assert_eq!(n(&e["absolute_start_tick"]), day as u64 * DAY);
            assert_eq!(n(&e["observation_tick"]), day as u64 * DAY + 43200 * HZ);
            assert_eq!(n(&e["update_tick"]), (day as u64 + 1) * DAY);
            assert_eq!(e["extra_before"], json!(order));
            assert_eq!(a(&e["rows"]).len(), pop);
            assert!(e["boundary"]
                .as_object()
                .unwrap()
                .values()
                .all(|v| v == true));
            assert_eq!(runs.len(), vehicles.len() * 2);
            assert_eq!(runs.len() as u64, n(&e["physical_runs"]));
            assert_eq!(runs.len() as u64, n(&e["road_completed_runs"]));
            assert_eq!(n(&e["road_cancelled_runs"]) + n(&e["road_active_runs"]), 0);
            assert_eq!(n(&e["executed_steps"]) + n(&e["skipped_steps"]), DAY / 4);
            assert_eq!(n(&full["arm"]["epochs"][day]["executed_steps"]), DAY / 4);
            assert_eq!(n(&full["arm"]["epochs"][day]["skipped_steps"]), 0);
            assert_eq!(n(&p["work"]["steps"]), DAY / 4);
            for x in p["phase_s"].as_object().unwrap().values() {
                assert!(x.as_f64().unwrap() >= 0.);
            }
            let mut expected_rank = [0u64; 36];
            let mut vehicle_runs = vec![vec![]; vehicles.len()];
            let mut by_run = vec![Vec::<usize>::new(); runs.len()];
            let mut loads = vec![Vec::<usize>::new(); runs.len()];
            let mut class_counts = BTreeMap::<String, u64>::new();
            for (i, r) in runs.iter().enumerate() {
                let v = n(&r[1]) as usize;
                let h = n(&r[2]) as usize;
                let d = n(&r[3]) as usize;
                assert!(h < 16 && d < 16 && h != d);
                assert_eq!(r[4], json!(route(h, d, v)));
                assert_eq!(r[8], "Done");
                assert_eq!(r[5], r[10]);
                assert!(n(&r[5]) < n(&r[11]) && n(&r[11]) <= DAY);
                let w = match s(&r[0]) {
                    "Car" => 7680,
                    "Bus" => 15360,
                    "Truck" => 19200,
                    _ => panic!(),
                };
                assert_eq!(n(&r[9]), w);
                assert!(a(&r[12]).len() as u64 * Q <= n(&r[6]));
                for ed in a(&r[4]) {
                    expected_rank[n(ed) as usize] += w;
                }
                *class_counts.entry(s(&r[0]).to_owned()).or_default() += 1;
                vehicle_runs[v].push(i);
                checked[1] += 1;
            }
            for (i, pair) in vehicle_runs.iter().enumerate() {
                assert_eq!(pair.len(), 2);
                let (r, t) = (&runs[pair[0]], &runs[pair[1]]);
                assert_eq!(r[0], t[0]);
                assert_eq!(r[2], t[3]);
                assert_eq!(r[3], t[2]);
                assert!(n(&r[11]) <= n(&t[5]));
                assert_eq!(vehicles[i]["at"], r[2]);
                assert!(vehicles[i]["active"].is_null());
                assert!(n(&vehicles[i]["ready"]) <= DAY);
            }
            assert_eq!(e["road_totals"], src["road_cumulative"]);
            for (i, r) in a(&e["road_totals"]).iter().enumerate() {
                assert_eq!(r, &json!([expected_rank[i], expected_rank[i]]));
                let upper = 800
                    * (DAY / 4
                        - if i == 32 || i == 33 {
                            2 * 3600 * HZ / 4
                        } else {
                            0
                        });
                assert!(expected_rank[i] <= upper);
                checked[2] += 1;
            }
            assert!(a(&src["pending"])
                .iter()
                .chain(a(&src["queues"]))
                .all(|v| a(v).is_empty()));
            let mut map = BTreeMap::<usize, usize>::new();
            let mut mode_count = BTreeMap::<String, [u64; 3]>::new();
            for (i, o) in owners.iter().enumerate() {
                let id = s(&o[0])
                    .strip_prefix('r')
                    .unwrap()
                    .parse::<usize>()
                    .unwrap();
                assert!(map.insert(id, i).is_none());
                assert_eq!(n(&o[2]), Q);
                assert_eq!(a(&o[3]).len(), 2);
                for l in a(&o[3]) {
                    assert_eq!(a(&l["rides"]).len(), 1);
                    let ri = n(&l["rides"][0]) as usize;
                    assert_eq!(runs[ri][0], o[1]);
                    by_run[ri].push(i);
                }
            }
            let mut total_g = 0u64;
            let mut freight_mass = [0u64; 2];
            assert_eq!(freight.len(), freight_source.len());
            for (i, r) in freight.iter().enumerate() {
                assert_eq!(s(&r[0]), freight_source[i].0);
                assert_eq!(n(&r[1]), freight_source[i].1);
                let ri = n(&r[2]) as usize;
                assert_eq!(runs[ri][0], "Truck");
                assert_eq!(n(&r[3]), day as u64 * DAY + n(&runs[ri][5]));
                assert_eq!(r[4]["Delivered"]["tick"], runs[ri][11]);
                let g = n(&r[1]);
                total_g += g;
                let group = usize::from(i * 5 >= freight.len() * 3);
                freight_mass[group] += g;
                let dep = n(&runs[ri][5]) / HZ;
                let lo = if group == 0 { 32400 } else { 54000 };
                assert!((lo..lo + 3600).contains(&dep));
                loads[ri].push(i);
                checked[3] += 1;
            }
            assert_eq!(total_g, 1000000);
            assert_eq!(n(&e["cargo_requested_g"]), total_g);
            assert_eq!(n(&e["cargo_delivered_g"]), total_g);
            for (i, r) in runs.iter().enumerate() {
                let mut boarded = a(&r[12]).iter().map(|v| n(v) as usize).collect::<Vec<_>>();
                boarded.sort_unstable();
                assert_eq!(boarded, by_run[i]);
                let mut loaded = a(&r[13]).iter().map(|v| n(v) as usize).collect::<Vec<_>>();
                loaded.sort_unstable();
                assert_eq!(loaded, loads[i]);
                assert!(loads[i].iter().map(|&k| n(&freight[k][1])).sum::<u64>() <= n(&r[7]));
            }
            let (mut req, mut trunc, mut cross) = (0u64, 0u64, 0u64);
            let mut access = [[0u64; 2]; 16];
            let mut mode_elapsed = BTreeMap::<String, u64>::new();
            for (i, r) in a(&e["rows"]).iter().enumerate() {
                assert_eq!(n(&r[0]), i as u64);
                let h = i % 16;
                assert_eq!(n(&r[1]), h as u64);
                let (pur, mode0) = purpose_mode(i, pop);
                let (pur, mode) = if extra.contains(&i) {
                    assert_eq!(mode0, "Stationary");
                    (2, "Car")
                } else {
                    (pur, mode0)
                };
                assert_eq!(s(&r[2]), mode);
                let b = mode_count.entry(mode.into()).or_default();
                b[0] += 1;
                checked[0] += 1;
                if mode == "Stationary" {
                    assert!(r[3].is_null() && r[4].is_null() && a(&r[5]).is_empty());
                    assert!(!map.contains_key(&i));
                    continue;
                }
                let d = dest(i, h);
                assert_eq!(n(&r[3]), d as u64);
                if !extra.contains(&i) {
                    assert_eq!(a(r)[..5], a(&base[i])[..5]);
                }
                let rel = a(&r[4]);
                let done = a(&r[5]);
                assert_eq!(rel.len(), 2);
                assert_eq!(done.len(), 2);
                let win = windows(pur);
                for j in 0..2 {
                    let t = n(&rel[j]);
                    assert!((win[j].0 * HZ..win[j].1 * HZ).contains(&t));
                    let individual = nominal(i, win[j], j);
                    if mode != "Bus" {
                        assert_eq!(t, individual);
                    } else if day == 0 {
                        let err = t.abs_diff(individual);
                        bus_sum += err;
                        bus_max = bus_max.max(err);
                        bus_legs += 1;
                    }
                    if day == 0 {
                        projection.entry((pur, mode.into(), j)).or_default().push(t);
                    }
                    assert!(n(&done[j]) >= t && n(&done[j]) <= DAY);
                    trunc += n(&done[j]) - t;
                    *mode_elapsed.entry(mode.into()).or_default() += n(&done[j]) - t;
                    if mode == "Car" || mode == "Bus" {
                        let oi = map[&i];
                        let l = &owners[oi][3][j];
                        assert_eq!(n(&l["release"]), day as u64 * DAY + t);
                        assert_eq!(n(&l["access_in"]), 0);
                        assert_eq!(n(&l["access_out"]), HZ);
                        assert_eq!(n(&l["dwell_before"]), if j == 0 { 0 } else { 3600 * HZ });
                        let ri = n(&l["rides"][0]) as usize;
                        let rr = &runs[ri];
                        assert_eq!(n(&rr[5]), t);
                        assert_eq!(n(&done[j]), n(&rr[11]) + HZ);
                        assert_eq!(
                            [n(&rr[2]), n(&rr[3])],
                            if j == 0 {
                                [h as u64, d as u64]
                            } else {
                                [d as u64, h as u64]
                            }
                        );
                        if mode == "Bus" {
                            let rep = by_run[ri]
                                .iter()
                                .map(|&oi| {
                                    s(&owners[oi][0])
                                        .strip_prefix('r')
                                        .unwrap()
                                        .parse::<usize>()
                                        .unwrap()
                                })
                                .min()
                                .unwrap();
                            assert_eq!(t, nominal(rep, win[j], j));
                            assert!(by_run[ri].len() <= 25);
                        }
                    } else {
                        let len = if h / 8 == d / 8 { 200 } else { 500 };
                        let travel = (len * 5 * HZ).div_ceil(7 * 4) * 4 + HZ;
                        assert_eq!(
                            n(&done[j]),
                            if j == 0 {
                                t + travel
                            } else {
                                t.max(n(&done[0]) + 3600 * HZ) + travel
                            }
                        );
                        assert!(!map.contains_key(&i));
                    }
                    checked[4] += 1;
                }
                assert!(n(&done[1]) >= n(&done[0]) + 3600 * HZ);
                req += 2;
                b[1] += 2;
                b[2] += 2;
                cross += 2 * u64::from(h / 8 != d / 8);
                access[h][1] += 1;
                access[h][0] +=
                    u64::from(n(&done[0]) <= 43200 * HZ && n(&done[0]) - n(&rel[0]) <= 120 * HZ);
            }
            let met = &e["metrics"];
            assert_eq!(met["requested"], req);
            assert_eq!(met["completed"], req);
            assert_eq!(met["censored"], 0);
            assert_eq!(met["truncated_ticks"], trunc);
            assert_eq!(met["by_mode"], json!(mode_count));
            assert_eq!(met["access"], json!(access));
            assert_eq!(met["cross_side_requested"], cross);
            assert_eq!(met["cross_side_completed"], cross);
            assert_eq!(n(&met["completed_chains"]), req / 2);
            assert_eq!(req, 6 * pop as u64 / 5 + 2 * extra.len() as u64);
            for (class, k) in [("Car", "car_ledger"), ("Bus", "bus_ledger")] {
                let v = mode_count[class][0] * Q;
                let l = &src[k];
                assert_eq!(n(&l["owner_q"]), v);
                assert_eq!(n(&l["done_q"]), v);
                assert_eq!(n(&l["requested_leg_q"]), 2 * v);
                assert_eq!(n(&l["completed_leg_q"]), 2 * v);
                assert_eq!(n(&l["completed_chain_q"]), v);
                assert_eq!(
                    n(&l["waiting_q"]) + n(&l["onboard_q"]) + n(&l["egress_q"]),
                    0
                );
            }
            let mut add = vec![];
            let mut used = [0usize; 16];
            if day < 2 {
                for i in 3 * pop / 5..pop {
                    let h = i % 16;
                    let d = dest(i, h);
                    if !extra.contains(&i)
                        && used[h] < quota
                        && access[h][1] > 0
                        && access[h][0] * 2 >= access[h][1]
                        && cap[d] < 2 * quota
                    {
                        used[h] += 1;
                        cap[d] += 1;
                        add.push(i);
                    }
                }
            }
            assert_eq!(e["activated_after"], json!(add));
            assert_eq!(e["destination_spare_used"], json!(cap));
            for &i in &add {
                assert!(extra.insert(i));
                order.push(i);
            }
            day_out.push(json!({"day":day,"requested":req,"completed":req,"new_activated":add.len(),"mean_elapsed_s":trunc as f64/HZ as f64/req as f64,"fast_access_good":access.iter().map(|x|x[0]).sum::<u64>(),"fast_access_total":access.iter().map(|x|x[1]).sum::<u64>(),"qualifying_homes":access.iter().filter(|x|x[1]>0&&x[0]*2>=x[1]).count(),"cross_side_legs":cross,"runs":runs.len(),"vehicles":vehicles.len(),"class_runs":class_counts,"bridge_ranks":&expected_rank[32..],"freight_mass_by_profile_g":freight_mass,"executed_steps":e["executed_steps"],"skipped_steps":e["skipped_steps"],"transfer_operations":p["work"]["transfer_operations"],"peak_queue_slots":p["work"]["peak_queue_slots"],"mode_elapsed_ticks":mode_elapsed}));
        }
        let mut proj = vec![];
        for ((purpose, mode, j), mut ts) in projection {
            ts.sort_unstable();
            let (lo, hi) = windows(purpose)[j];
            let width = (hi - lo) * HZ;
            let len = ts.len() as u64;
            let z = ts
                .iter()
                .enumerate()
                .map(|(i, &t)| {
                    ((i as u64 + 1) * width)
                        .abs_diff(len * (t - lo * HZ))
                        .max((i as u64 * width).abs_diff(len * (t - lo * HZ)))
                })
                .max()
                .unwrap();
            proj.push(json!({"purpose":purpose,"mode":mode,"leg":j,"n":len,"cdf_sup_vs_uniform":z as f64/(width*len)as f64}));
        }
        output.push(json!({"population":pop,"days":day_out,"source_projection":proj,"bus_nominal_offset_mean_s":bus_sum as f64/bus_legs as f64/HZ as f64,"bus_nominal_offset_max_s":bus_max as f64/HZ as f64,"bus_nominal_offset_legs":bus_legs}));
    }
    println!(
        "{}",
        json!({"scope":"Independent receipt and exact source/rank/owner/activation reconstruction on four primary jump arms, plus full-source and normalized-epoch structural equality of paired full arms; not independent traffic integration","paired_primary_days":24,"jump_owner_day_records":checked[0],"jump_run_records":checked[1],"jump_road_rank_rows":checked[2],"jump_freight_rows":checked[3],"jump_person_legs":checked[4],"same_law_primary_parity":true,"scales":output})
    );
}
