// V02 standalone raw audit. No solver, policy or gate imports.
use serde_json::Value as V;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufRead, BufReader},
};
const RAW: &str = "artifacts/q13_route_certification/raw";
const D: &str = "results/q13_route_certification/C06/1";
fn raw(id: &str) -> impl BufRead {
    BufReader::new(zstd::Decoder::new(fs::File::open(format!("{RAW}/{id}.zst")).unwrap()).unwrap())
}
fn f(x: &V) -> f64 {
    x.as_f64().unwrap()
}
fn int(x: f64) -> i128 {
    let scale = (1u64 << 60) as f64;
    let n = (x * scale) as i128;
    assert_eq!(n as f64 / scale, x);
    n
}
fn main() {
    let start = f64::from_bits(4675665019499708430);
    let mut costs = vec![];
    for a in [1., 2.] {
        for b in [1., 2.] {
            let mut t = start + 1. + a + 1. + b;
            for _ in 0..100 {
                t += 0.1
            }
            let p = if (t / 60.).floor() == 658. {
                2. + 6. * 2f64.powi(-37)
            } else {
                0.
            };
            t += 59.5;
            t += p;
            let d = if (t / 60.).floor() == 660. { 54. } else { 0. };
            costs.push(t + 1. + d - start);
        }
    }
    println!("four paths {costs:?}");
    assert_eq!(costs.into_iter().reduce(f64::min), Some(76.49999999985448));
    let m: V = serde_json::from_reader(raw(fs::read_to_string(format!("{RAW}/manifest"))
        .unwrap()
        .trim()))
    .unwrap();
    let st = &m["static"];
    let ids = st["link_ids"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, x)| (x.as_str().unwrap(), i))
        .collect::<HashMap<_, _>>();
    let turns = st["allowed_turns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| (ids[x[0].as_str().unwrap()], ids[x[1].as_str().unwrap()]))
        .collect::<HashSet<_>>();
    let free = st["groups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| f(&x[0]) / f(&x[1]).min(f(&st["classes"][0][0])))
        .collect::<Vec<_>>();
    let mut closed = HashMap::new();
    for w in st["windows"].as_array().unwrap() {
        if f(&w[3]) <= 0. {
            assert!(closed
                .insert(w[0].as_u64().unwrap(), f(&w[1])..f(&w[2]))
                .is_none());
        }
    }
    let keys = fs::read_to_string(format!("{D}/keys.tsv")).unwrap();
    let report: V = serde_json::from_slice(&fs::read(format!("{D}/policy.json")).unwrap()).unwrap();
    for name in [
        "fixed",
        "spillback_enroute_off",
        "spillback_enroute_on",
        "uncontrolled_q08_enroute_on",
    ] {
        let arm = &report["fresh"]["arms"][name];
        let traj: V =
            serde_json::from_reader(raw(arm["trajectory_sha256"].as_str().unwrap())).unwrap();
        let mut delay = vec![0.; 1440 * free.len()];
        for e in traj["entries"].as_array().unwrap() {
            delay[f(&e[0]) as usize * free.len() + f(&e[1]) as usize] = f(&e[2]);
        }
        for gen in ["legacy", "candidate"] {
            let key = format!("fresh-{name}-{gen}\t");
            let mut rows = raw(keys.lines().find_map(|l| l.strip_prefix(&key)).unwrap()).lines();
            let mut stats = [(0i128, 0i128, 0i128, 0i128); 2];
            for line in raw(arm["trips_sha256"].as_str().unwrap()).lines().skip(1) {
                let line = line.unwrap();
                let x: Vec<_> = line.split(',').collect();
                if x[1] != "0" || x[2].parse::<usize>().unwrap() % 2 != 0 {
                    continue;
                }
                let val = |i: usize| x[i].parse::<f64>().unwrap();
                let row: V = serde_json::from_str(&rows.next().unwrap().unwrap()).unwrap();
                let r = &row["route"];
                assert_eq!(val(0) as i128, stats[0].0);
                assert_eq!(r["trip_id"], stats[0].0 as u64);
                let path = r["incumbent_path"].as_array().unwrap();
                let mut seen = HashSet::new();
                let mut t = val(10);
                let mut last = None;
                for c in path {
                    let id = c.as_u64().unwrap();
                    let i = id as usize;
                    assert!(seen.insert(i));
                    if let Some(j) = last {
                        assert!(turns.contains(&(j, i)))
                    } else {
                        assert_eq!(i, val(5) as usize)
                    }
                    last = Some(i);
                    let wait = |s: f64| {
                        closed
                            .get(&id)
                            .filter(|w| w.contains(&s))
                            .map_or(s, |w| w.end)
                    };
                    t = wait(t);
                    t = wait(t + free[i] + delay[((t / 60.) as usize).min(1439) * free.len() + i]);
                }
                assert_eq!(last, Some(val(6) as usize));
                let lo = f(&r["lower_s"]);
                let hi = f(&r["upper_s"]);
                assert_eq!(hi, t - val(10));
                assert!(0. <= lo && lo <= hi);
                if r["status"] == "Exact" {
                    assert_eq!(lo, hi)
                }
                let peak = (25200.0..36000.0).contains(&val(9)) && val(13) != 0.;
                let censored = gen == "candidate" && !(val(11) <= 86400.);
                let cost = int((val(11).min(86400.) - val(10)).max(0.));
                for s in &mut stats[..=peak as usize] {
                    s.0 += 1;
                    s.1 += (cost - int(hi)).max(0);
                    s.2 += (cost - int(lo)).max(0);
                    s.3 += censored as i128;
                }
            }
            assert!(rows.next().is_none());
            for ((n, l, h, c), label) in stats.into_iter().zip(["all", "peak"]) {
                let key = if gen == "legacy" {
                    format!("prior_capped_{label}")
                } else {
                    label.into()
                };
                let q = &arm[key.as_str()];
                assert_eq!(n, if label == "all" { 28613 } else { 8433 });
                assert_eq!(q["censored"], c as u64);
                assert!(int(f(&q["lower_s"])) * n <= l);
                if c > 0 {
                    assert!(q["upper_s"].is_null() && q["unbounded"] == true)
                } else {
                    assert!(int(f(&q["upper_s"])) * n >= h)
                }
                println!("{name} {key} n={n} censored={c} exact numerator 2^-60 s {l} {h} (upper before censoring)");
            }
        }
    }
}
