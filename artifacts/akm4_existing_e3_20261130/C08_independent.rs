// Independent audit of raw owner clocks and the fixed E3 factorial.
// No MetroFlow imports, no traffic reintegration.
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
const HZ: u64 = 32;
const H: u64 = 86400 * HZ;
const NOON: u64 = 43200 * HZ;
const FAST: u64 = 120 * HZ;
fn n(x: &Value) -> u64 {
    x.as_u64().unwrap()
}
fn a(x: &Value) -> &Vec<Value> {
    x.as_array().unwrap()
}
fn dest(id: usize, h: usize) -> usize {
    let q = id / 16;
    let group = if q % 2 == 0 { 1 - h / 8 } else { h / 8 };
    group * 8 + (h % 8 + 1 + (id / 32) % 7) % 8
}
fn source(row: &Value) -> Vec<Value> {
    a(row)[..5].to_vec()
}
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let root = Path::new(&root);
    let mut checked = 0u64;
    let mut legs = 0;
    let mut epochs = 0;
    let mut arrivals = 0;
    let mut updates = 0;
    let mut activation_checks = 0;
    let mut output = vec![];
    let mut arms_out = vec![];
    for pop in [1000usize, 100000] {
        let mut arms = BTreeMap::<(usize, usize), Value>::new();
        for b in 0..=1 {
            for g in 0..=1 {
                let x: Value = serde_json::from_slice(
                    &fs::read(root.join(format!("n{pop}_b{b}_g{g}.json"))).unwrap(),
                )
                .unwrap();
                assert_eq!(n(&x["population"]), pop as u64);
                assert_eq!(x["bypass"], b == 1);
                assert_eq!(x["feedback"], g == 1);
                assert_eq!(x["status"], "COMPLETE_THREE_DAYS");
                assert_eq!(x["release_accepted"], false);
                assert_eq!(a(&x["epochs"]).len(), 3);
                arms.insert((b, g), x);
            }
        }
        let base = a(&arms[&(0, 0)]["epochs"][0]["rows"]);
        let init_sha = &arms[&(0, 0)]["initial_registry_sha256"];
        let src_sha = &arms[&(0, 0)]["source_sha256"];
        let base_source: Vec<_> = base.iter().map(source).collect();
        let r = pop.div_ceil(1600);
        for (&(b, g), x) in &arms {
            assert_eq!(&x["initial_registry_sha256"], init_sha);
            assert_eq!(&x["source_sha256"], src_sha);
            assert_eq!(
                x["epochs"][0]["source_od_sha256"],
                arms[&(0, 0)]["epochs"][0]["source_od_sha256"]
            );
            assert_eq!(
                x["epochs"][0]["physical_sha256"],
                arms[&(b, 0)]["epochs"][0]["physical_sha256"]
            );
            assert_eq!(
                x["epochs"][0]["input_sha256"],
                arms[&(b, 0)]["epochs"][0]["input_sha256"]
            );
            let mut active = BTreeSet::<usize>::new();
            let mut order = Vec::<usize>::new();
            let mut cap = [0usize; 16];
            let mut day_out = vec![];
            for (day, e) in a(&x["epochs"]).iter().enumerate() {
                epochs += 1;
                assert_eq!(n(&e["day"]), day as u64);
                assert_eq!(n(&e["absolute_start_tick"]), day as u64 * H);
                assert_eq!(n(&e["observation_tick"]), day as u64 * H + NOON);
                assert_eq!(n(&e["update_tick"]), (day as u64 + 1) * H);
                assert_eq!(e["extra_before"], json!(order));
                let rows = a(&e["rows"]);
                assert_eq!(rows.len(), pop);
                let mut m = BTreeMap::<String, [u64; 3]>::new();
                let mut access = [[0u64; 2]; 16];
                let mut req = 0u64;
                let mut done = 0u64;
                let mut trunc = 0u64;
                let mut chains = 0u64;
                let mut cross = 0u64;
                let mut crossdone = 0u64;
                for (id, v) in rows.iter().enumerate() {
                    let z = a(v);
                    assert_eq!(z.len(), 6);
                    assert_eq!(n(&z[0]), id as u64);
                    let h = n(&z[1]) as usize;
                    assert_eq!(h, id % 16);
                    let mode = z[2].as_str().unwrap();
                    let completed = a(&z[5]);
                    checked += 1;
                    if active.contains(&id) {
                        assert_eq!(base[id][2], "Stationary");
                        assert_eq!(mode, "Car");
                        assert_eq!(n(&z[3]), dest(id, h) as u64);
                        let rel = a(&z[4]);
                        assert!((36000 * HZ..39600 * HZ).contains(&n(&rel[0])));
                        assert!((46800 * HZ..50400 * HZ).contains(&n(&rel[1])));
                    } else {
                        assert_eq!(source(v), base_source[id]);
                    }
                    let bucket = m.entry(mode.into()).or_default();
                    bucket[0] += 1;
                    if mode == "Stationary" {
                        assert!(z[3].is_null() && z[4].is_null() && completed.is_empty());
                        continue;
                    }
                    let d = n(&z[3]) as usize;
                    assert!(d < 16 && d != h);
                    assert_eq!(completed.len(), 2);
                    let rel = a(&z[4]);
                    let l0 = n(&rel[0]);
                    let l1 = n(&rel[1]);
                    let t0 = n(&completed[0]);
                    let t1 = n(&completed[1]);
                    assert!(l0 < l1 && t0 >= l0 && t1 >= l1 && t1 >= t0 + 3600 * HZ && t1 <= H);
                    req += 2;
                    done += 2;
                    chains += 1;
                    trunc += t0 - l0 + t1 - l1;
                    bucket[1] += 2;
                    bucket[2] += 2;
                    access[h][1] += 1;
                    access[h][0] += u64::from(t0 <= NOON && t0 - l0 <= FAST);
                    if d / 8 != h / 8 {
                        cross += 2;
                        crossdone += 2;
                    }
                    legs += 2;
                    arrivals += 2;
                }
                assert_eq!(
                    e["metrics"],
                    json!({"requested":req,"completed":done,"censored":req-done,"truncated_ticks":trunc,"completed_chains":chains,"cross_side_requested":cross,"cross_side_completed":crossdone,"by_mode":m,"access":access})
                );
                assert_eq!(req, 2 * (pop * 60 / 100 + active.len()) as u64);
                assert_eq!(done, req);
                let bd = e["boundary"].as_object().unwrap();
                assert!(bd.values().all(|z| z == true));
                assert_eq!(n(&e["road_completed_runs"]), n(&e["physical_runs"]));
                assert_eq!(n(&e["road_cancelled_runs"]) + n(&e["road_active_runs"]), 0);
                assert_eq!(n(&e["physical_vehicles"]) * 2, n(&e["physical_runs"]));
                assert_eq!(e["cargo_requested_g"], 1000000);
                assert_eq!(e["cargo_delivered_g"], 1000000);
                assert_eq!(n(&e["executed_steps"]) + n(&e["skipped_steps"]), H / 4);
                let road = a(&e["road_totals"]);
                assert_eq!(road.len(), 34 + 2 * b);
                for p in road {
                    assert_eq!(p[0], p[1]);
                }
                assert!(road[32..].iter().all(|p| n(&p[0]) > 0));
                let mut new = vec![];
                let mut used = [0usize; 16];
                if g == 1 && day < 2 {
                    updates += 1;
                    // Independent ordered list of eligible inactive IDs, then capacity admission.
                    let candidates = (0..pop)
                        .filter(|&i| {
                            base[i][2] == "Stationary"
                                && !active.contains(&i)
                                && access[i % 16][1] > 0
                                && 2 * access[i % 16][0] >= access[i % 16][1]
                        })
                        .collect::<Vec<_>>();
                    for id in candidates {
                        let h = id % 16;
                        let d = dest(id, h);
                        activation_checks += 1;
                        if used[h] == r || cap[d] == 2 * r {
                            continue;
                        }
                        used[h] += 1;
                        cap[d] += 1;
                        new.push(id);
                    }
                }
                assert_eq!(e["activated_after"], json!(new));
                assert_eq!(e["destination_spare_used"], json!(cap));
                let new_n = new.len();
                for id in new {
                    assert!(active.insert(id));
                    order.push(id);
                }
                day_out.push(json!({"day":day,"requested":req,"completed":done,"new":new_n,"active_extra_after":active.len(),"truncated_ticks":trunc,"mean_elapsed_s":trunc as f64/req as f64/HZ as f64,"total_elapsed_h":trunc as f64/HZ as f64/3600.,"fast_access_good":access.iter().map(|z|z[0]).sum::<u64>(),"fast_access_total":access.iter().map(|z|z[1]).sum::<u64>(),"qualifying_homes":access.iter().filter(|z|z[1]>0&&2*z[0]>=z[1]).count(),"cross_side_requested":cross,"road_completed_runs":n(&e["road_completed_runs"]),"physical_vehicles":n(&e["physical_vehicles"]),"bridge_ranks":road[32..]}));
            }
            arms_out.push(json!({"population":pop,"bypass":b,"feedback":g,"days":day_out}));
        }
        for day in 0..3 {
            let vals = |field: &str| {
                [
                    n(&arms[&(0, 0)]["epochs"][day]["metrics"][field]) as i64,
                    n(&arms[&(1, 0)]["epochs"][day]["metrics"][field]) as i64,
                    n(&arms[&(0, 1)]["epochs"][day]["metrics"][field]) as i64,
                    n(&arms[&(1, 1)]["epochs"][day]["metrics"][field]) as i64,
                ]
            };
            let contrast = |x: [i64; 4]| [x[1] - x[0], (x[3] - x[2]) - (x[1] - x[0])];
            let rr = vals("requested");
            let tt = vals("truncated_ticks");
            if day == 0 {
                assert_eq!(contrast(rr)[1], 0);
                assert_eq!(contrast(tt)[1], 0);
            }
            output.push(json!({"population":pop,"day":day,"arm_order":["00","10","01","11"],"requested":rr,"requested_fixed_and_feedback_contrast":contrast(rr),"total_elapsed_ticks":tt,"elapsed_fixed_and_feedback_contrast_ticks":contrast(tt)}));
        }
    }
    println!(
        "{}",
        json!({"scope":"independent raw owner clock, source identity, capacity/activation, causal update, terminal ledger and factorial audit; not independent road integration","owner_epoch_records":checked,"requested_legs":legs,"actual_completed_legs":arrivals,"epochs":epochs,"enabled_slow_updates":updates,"activation_candidate_checks":activation_checks,"arms":arms_out,"contrasts":output})
    );
}
