use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
};
fn read(p: &str) -> V {
    serde_json::from_slice(&fs::read(p).unwrap_or_else(|e| panic!("{p}: {e}"))).unwrap()
}
fn hash(x: &V) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(x).unwrap()))
}
fn sha(p: &str) -> String {
    format!("{:x}", Sha256::digest(fs::read(p).unwrap()))
}
fn a(x: &V) -> &Vec<V> {
    x.as_array().unwrap()
}
fn s(x: &V) -> &str {
    x.as_str().unwrap()
}
fn f(x: &V) -> f64 {
    x.as_f64().unwrap()
}
fn new_id(x: &mut V) {
    x["identity"] = json!("");
    x["identity"] = json!(hash(x));
}
fn save(p: &str, x: &V) {
    fs::write(p, serde_json::to_vec(x).unwrap()).unwrap()
}
fn v(x: &V) -> usize {
    let z = f(x);
    assert!(z >= 0. && z.fract() == 0.);
    z as usize
}
fn xy(mm: &V) -> BTreeMap<String, [f64; 2]> {
    a(&mm["nodes"])
        .iter()
        .zip(a(&mm["xy"]))
        .map(|(id, p)| (s(id).into(), [f(&p[0]), f(&p[1])]))
        .collect()
}
fn dist(x: [f64; 2], y: [f64; 2]) -> f64 {
    (x[0] - y[0]).hypot(x[1] - y[1])
}
const D: f64 = 300.0;
const CITIES: [&str; 3] = [
    "river_weekday_s17",
    "coastal_weekend_s41",
    "valley_weekday_s7",
];

fn design(src: &str, dir: &str) {
    let mut input = read(&format!("{src}/manifest.json"));
    let mut mm = read(&format!("{src}/mm.json"));
    let rr = read(&format!("{dir}/base.json"));
    let st = &input["static"];
    assert_eq!(mm["manifest_static_identity"], st["identity"]);
    let mut mt = mm.clone();
    new_id(&mut mt);
    assert_eq!(mt["identity"], mm["identity"]);
    let mut sc = st.clone();
    new_id(&mut sc);
    eprintln!(
        "static digest matches base: {}",
        sc["identity"] == st["identity"]
    );
    let arcs = a(&st["route_arcs"]);
    let n = arcs.len();
    let coords = xy(&mm);
    let ids = a(&st["link_ids"]);
    let gr = a(&st["groups"]);
    let ix: BTreeMap<_, _> = ids.iter().enumerate().map(|(i, id)| (s(id), i)).collect();
    let mut before = vec![vec![]; n];
    let mut after = before.clone();
    let mut incoming: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let mut pairs = BTreeSet::new();
    for (i, r) in arcs.iter().enumerate() {
        assert_eq!(r[0], ids[i]);
        incoming.entry(s(&r[2]).into()).or_default().push(i);
        pairs.insert((s(&r[1]), s(&r[2])));
    }
    assert_eq!(st["incoming"], json!(incoming.values().collect::<Vec<_>>()));
    for r in a(&st["allowed_turns"]) {
        let (i, j) = (ix[s(&r[0])], ix[s(&r[1])]);
        after[i].push(j);
        before[j].push(i);
    }
    let mut score = vec![0.; n];
    let mut count = vec![0.; n];
    let frames = a(&rr["state_digests"]);
    assert_eq!(frames.len(), 288);
    for d in frames {
        let z = &d["cells"];
        for i in 0..n {
            let en = f(&z["entered"][i]);
            let through = en - count[i];
            assert!(through >= 0.);
            count[i] = en;
            let t_free = f(&gr[i][0]) / f(&gr[i][1]).min(10.);
            score[i] += D * f(&z["pending"][i]) + (D * f(&z["mass"][i]) - through * t_free).max(0.);
        }
    }
    let mut ranking: Vec<usize> = (0..n).collect();
    ranking.sort_by(|&i, &j| score[j].total_cmp(&score[i]).then(i.cmp(&j)));
    let mut out = String::from("rank,link,score_vehicle_s,entries\n");
    for (j, &i) in ranking.iter().enumerate() {
        out += &format!("{},{},{:.6},{}\n", j + 1, s(&ids[i]), score[i], count[i]);
    }
    fs::write(format!("{dir}/ranking.csv"), out).unwrap();
    let mut best = None;
    let mut utility = 0.;
    for (rank, &b) in ranking.iter().enumerate() {
        for &p in &before[b] {
            for &q in &after[b] {
                let u = s(&arcs[p][1]);
                let w = s(&arcs[q][2]);
                if !u.starts_with('g') || !w.starts_with('g') || u == w || pairs.contains(&(u, w)) {
                    continue;
                }
                let len = 1.08 * dist(coords[u], coords[w]);
                if len < 100. {
                    continue;
                }
                let old = [p, b, q]
                    .iter()
                    .map(|&i| f(&gr[i][0]) / f(&gr[i][1]))
                    .sum::<f64>();
                let gain = old - len / 14.;
                if gain < 0.1 * old {
                    continue;
                }
                let val = gain * count[p].min(count[b]).min(count[q]);
                if val > utility {
                    utility = val;
                    best = Some((rank + 1, p, b, q, u.to_string(), w.to_string(), len, old));
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    let (rank, p, b, q, u, w, len, old) = best.expect("no legal bypass");
    let mut turns: Vec<[String; 2]> = serde_json::from_value(st["allowed_turns"].clone()).unwrap();
    let label = format!("z:{u}>{w}|0");
    assert!(s(&ids[n - 1]) < label.as_str());
    for i in 0..n {
        if arcs[i][2] == u
            && arcs[i][1] != w
            && (s(&ids[i]).starts_with("s:") || s(&ids[i]).starts_with("b:"))
        {
            turns.push([s(&ids[i]).into(), label.clone()]);
        }
        if arcs[i][1] == w
            && arcs[i][2] != u
            && (s(&ids[i]).starts_with("s:") || s(&ids[i]).starts_with("b:"))
        {
            turns.push([label.clone(), s(&ids[i]).into()]);
        }
    }
    turns.sort();
    incoming.get_mut(&w).unwrap().push(n);
    let meta = json!({"rank":rank,"score":score[b],"old_entries":count[b],"path":[p,b,q],"b":b,"bid":ids[b],"new":n,"sid":label,"u":u,"v":w,"L":len,"old_cost_s":old,"new_cost_s":len/14.,"xy":[coords[&u],coords[&w]],"base_manifest":sha(&format!("{src}/manifest.json")),"base_mm":sha(&format!("{src}/mm.json"))});
    let st = &mut input["static"];
    for (k, val) in [
        ("link_ids", json!(label)),
        ("route_arcs", json!([label, u, w])),
        ("route_costs", json!([label, len / 14.])),
        ("groups", json!([len, 14., 1.1, 1.1, len * 2., 3.])),
        ("signals", V::Null),
    ] {
        st[k].as_array_mut().unwrap().push(val);
    }
    st["allowed_turns"] = json!(turns);
    st["incoming"] = json!(incoming.into_values().collect::<Vec<_>>());
    new_id(st);
    mm["manifest_static_identity"] = st["identity"].clone();
    new_id(&mut mm);
    save(&format!("{dir}/alt.manifest.json"), &input);
    save(&format!("{dir}/alt.mm.json"), &mm);
    save(&format!("{dir}/design.json"), &meta);
    println!("{dir} {meta}");
}
fn export(src: &str, dir: &str, verified: &str) {
    let des = read(&format!("{dir}/design.json"));
    let b = v(&des["b"]);
    let k = v(&des["new"]);
    let before = read(&format!("{src}/manifest.json"));
    let mm0 = read(&format!("{src}/mm.json"));
    let after = read(&format!("{dir}/alt.manifest.json"));
    let mm = read(&format!("{dir}/alt.mm.json"));
    assert_eq!(before["calendar"], after["calendar"]);
    let mut m0 = mm0.clone();
    m0["identity"] = mm["identity"].clone();
    m0["manifest_static_identity"] = mm["manifest_static_identity"].clone();
    assert_eq!(m0, mm);
    let st = &after["static"];
    let xy = xy(&mm);
    let arcs = a(&st["route_arcs"]);
    let groups = a(&st["groups"]);
    for key in ["groups", "route_arcs", "route_costs", "link_ids", "signals"] {
        assert_eq!(a(&before["static"][key]), &a(&st[key])[..k]);
    }
    let mut zones: BTreeMap<String, [usize; 3]> = BTreeMap::new();
    for item in a(&st["activities"]) {
        let sub: V = serde_json::from_str(s(&item[0])).unwrap();
        let z = zones.entry(s(&item[2]).to_string()).or_default();
        z[match s(&sub["kind"]) {
            "residential" => 0,
            "job" => 1,
            _ => 2,
        }] += 1;
    }
    let nodes: Vec<_> = xy
        .iter()
        .map(|(id, p)| json!([id, p[0], p[1], zones.get(id).copied().unwrap_or_default()]))
        .collect();
    let num: BTreeMap<_, _> = xy
        .keys()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    let mut cut = None;
    let mut best = 0.;
    for deg in 0..360 {
        let t = (deg as f64).to_radians();
        let n = [t.cos(), t.sin()];
        let proj = |i: usize, j: usize| {
            let z = xy[s(&arcs[i][j])];
            z[0] * n[0] + z[1] * n[1]
        };
        let lo = proj(b, 1).max(proj(k, 1));
        let hi = proj(b, 2).min(proj(k, 2));
        if hi - lo > best {
            best = hi - lo;
            cut = Some((n, (lo + hi) * 0.5));
        }
    }
    let (n, c) = cut.expect("no common oriented section");
    let pos = |z: [f64; 2]| z[0] * n[0] + z[1] * n[1] >= c;
    let mut lines = vec![];
    let mut cross = vec![];
    for (i, r) in arcs.iter().enumerate() {
        let u = s(&r[1]);
        let w = s(&r[2]);
        let g = &groups[i];
        let sign = pos(xy[w]) as i32 - pos(xy[u]) as i32;
        cross.push(sign);
        lines.push(json!([r[0], num[u], num[w], g[0], g[1], g[2], g[4], sign]));
    }
    assert_eq!((cross[b], cross[k]), (1, 1));
    let mut dataset = json!({"city":mm["case"],"nodes":nodes,"links":lines,"design":des,"section":[n[0],n[1],c],"resolution_s":300,"arms":[]});
    let mut tab=String::from("scenario,time_s,orig_out_5min,bypass_out_5min,gate_forward_5min,gate_reverse_5min,orig_stock,bypass_stock,network_road,pending,car_in_system,freight_in_system,bus_in_system,admitted_or_queued,exits,source_wait_s,node_wait_s,total_wait_h,physical_cycles,state_sha256\n");
    let mut sums = vec![];
    let mut totals = vec![];
    let mut waits = vec![];
    let old = read(verified);
    for (ai, arm) in ["base", "alt"].iter().enumerate() {
        let path = format!("{dir}/{arm}.json");
        let report = read(&path);
        let frames = a(&report["state_digests"]);
        assert_eq!(frames.len(), 288);
        let man = if ai == 0 {
            format!("{src}/manifest.json")
        } else {
            format!("{dir}/alt.manifest.json")
        };
        assert_eq!(report["manifest_sha256"], sha(&man));
        assert_eq!(
            report["executable_sha256"],
            env::var("MF_REBUILT_RUNNER").unwrap_or_else(|_|"01d60b56a803b8ca3debabc5fa83f8b42d4572846340ef47d10a91daf71a06dc".to_owned())
        );
        if ai == 0 {
            for ss in a(&old["state_digests"]) {
                let i = v(&ss["time_s"]) / 300 - 1;
                println!(
                    "{} historic t={} same={}",
                    mm["case"],
                    ss["time_s"],
                    frames[i]["sha256"] == ss["sha256"]
                );
            }
        }
        let mut out = vec![];
        let mut last = vec![0usize; k + 1];
        let mut entry = last.clone();
        let mut local = vec![0.; k + 1];
        let mut qsum = 0;
        let mut rsum = 0;
        let mut fsum = 0;
        let mut revsum = 0;
        let mut peak = 0;
        let mut peak_t = 0;
        let mut locks = 0;

        for (ii, d) in frames.iter().enumerate() {
            let cc = &d["cells"];
            let t = (ii + 1) * 300;
            assert_eq!(v(&d["time_s"]), t);
            let mut stk = 0;
            let mut pen = 0;
            let mut fw = 0;
            let mut rv = 0;
            let mut main = 0;
            let mut extra = 0;
            let mut mass = [0; 2];
            let mut small = vec![];
            assert_eq!(a(&cc["mass"]).len(), k + ai);
            for i in 0..k + ai {
                let en = v(&cc["entered"][i]);
                let ex = v(&cc["exited"][i]);
                let load = v(&cc["mass"][i]);
                let q = v(&cc["pending"][i]);
                assert_eq!(en, ex + load);
                let delta = ex.checked_sub(last[i]).unwrap();
                let plus = en.checked_sub(entry[i]).unwrap();
                last[i] = ex;
                entry[i] = en;
                if i == b {
                    main = delta;
                    mass[0] = load;
                }
                if i == k {
                    extra = delta;
                    mass[1] = load;
                }
                if cross[i] == 1 {
                    fw += delta;
                } else if cross[i] == -1 {
                    rv += delta;
                }
                stk += load;
                pen += q;
                let tf = f(&groups[i][0]) / f(&groups[i][1]).min(10.);
                local[i] += D * q as f64 + (D * load as f64 - tf * plus as f64).max(0.);
                if load + q + delta + plus > 0 {
                    small.push([i, load, q, delta, plus]);
                }
            }
            let admitted = v(&d["totals"][0]);
            let exits = v(&d["totals"][1]);
            let cycle = v(&d["stuck_census"]["physical_gridlock_cycles"]);
            locks += cycle;
            let led = a(&d["ledger"]);
            let mix: Vec<usize> = led.iter().map(|x| v(&x[0]) - v(&x[1])).collect();
            assert_eq!(mix.iter().sum::<usize>(), admitted - exits);
            assert_eq!(admitted - exits, stk + pen, "{} t={} pen={}", arm, t, pen);
            let sw = led.iter().map(|x| f(&x[2])).sum::<f64>();
            let nw = led.iter().map(|x| f(&x[3])).sum::<f64>();
            let wait = (sw + nw) / 3600.;
            qsum += pen;
            rsum += stk;
            fsum += fw;
            revsum += rv;
            if main > peak {
                peak = main;
                peak_t = t
            }
            tab+=&format!("{arm},{t},{main},{extra},{fw},{rv},{},{},{stk},{pen},{},{},{},{admitted},{exits},{sw:.8},{nw:.8},{wait:.8},{cycle},{}\n",mass[0],mass[1],mix[0],mix[1],mix[2],s(&d["sha256"]));
            out.push(json!({"t":t,"m":main,"b":extra,"fw":fw,"rv":rv,"ms":mass,"total":stk,"pending":pen,"mix":mix,"exit":exits,"wait":wait,"x":small}));
        }
        let tr = &report["multimodal"]["by_mode"]["transit"];
        let veh = &report["vehicles"];
        let rd = &report["road_totals"];
        let sum = json!({"arm":arm,"original":last[b],"bypass":last[k],"forward":fsum,"reverse":revsum,"peak":peak,"peak_t":peak_t,"wait_h":out.last().unwrap()["wait"],"source_h":f(&rd[4])/3600.,"stock_h":(rsum+qsum) as f64/12.,"cycles_frame_sum":locks,"vehicles":veh,"road_time_h":(f(&rd[3])-f(&rd[2]))/3600.,"car":report["car_travel_time_s"],"transit_completed":tr["completed"],"transit_requested":tr["requested"],"transit_time":tr["door_to_door_s"],"gate_holds":report["cycle_guard"]["holds"],"end":frames.last().unwrap()["sha256"],"raw_sha256":sha(&path),"wall_s":report["wall_s"],"manifest_sha256":report["manifest_sha256"],"runner":report["executable_sha256"],"step_s":report["step_s"]});
        println!(
            "{} {} main {} via {} gate {} wait {} road {} transit {}",
            mm["case"],
            arm,
            last[b],
            last[k],
            fsum,
            sum["wait_h"],
            sum["road_time_h"],
            tr["completed"]
        );
        dataset["arms"]
            .as_array_mut()
            .unwrap()
            .push(json!({"summary":sum,"frames":out}));
        sums.push(sum);
        totals.push(last);
        waits.push(local);
    }

    let mut links=String::from("index,link_id,tail,head,length_m,speed_m_s,capacity_per_s,storage_m,direction,base_exits,alt_exits,change,base_excess_s,alt_excess_s\n");
    for (i, r) in arcs.iter().enumerate() {
        links += &format!(
            "{},{},{},{},{:.6},{:.6},{},{:.6},{},{},{},{},{:.6},{:.6}\n",
            i,
            s(&r[0]),
            s(&r[1]),
            s(&r[2]),
            f(&groups[i][0]),
            f(&groups[i][1]),
            groups[i][2],
            f(&groups[i][4]),
            cross[i],
            totals[0][i],
            totals[1][i],
            totals[1][i] as i64 - totals[0][i] as i64,
            waits[0][i],
            waits[1][i]
        );
    }
    let mut deltas = json!({});
    for key in [
        "original",
        "forward",
        "reverse",
        "wait_h",
        "road_time_h",
        "stock_h",
        "peak",
    ] {
        let x = f(&sums[0][key]);
        let y = f(&sums[1][key]);
        deltas[key] = json!({"delta":y-x,"pct":(y-x)*100./x});
    }
    let ratio = (f(&sums[0]["original"]) - f(&sums[1]["original"])) / f(&sums[1]["bypass"]);
    deltas["substitution_ratio"] = json!(ratio);
    let mut delta_csv=String::from("time_s,delta_orig,via,delta_other_forward,delta_all_forward,delta_wait_h,delta_in_system,delta_exits\n");
    let mut changed = 0;
    for i in 0..288 {
        let x = &dataset["arms"][0]["frames"][i];
        let y = &dataset["arms"][1]["frames"][i];
        let dif = |key: &str| f(&y[key]) - f(&x[key]);
        let other = dif("fw") - dif("m") - dif("b");
        let wet = dif("wait");
        if dif("b") > 0. {
            changed += 1;
        }
        delta_csv += &format!(
            "{},{},{},{},{},{:.8},{},{}\n",
            x["t"],
            dif("m"),
            dif("b"),
            other,
            dif("fw"),
            wet,
            dif("total") + dif("pending"),
            dif("exit")
        );
    }
    deltas["active_bins"] = json!(changed);
    dataset["delta"] = deltas.clone();
    let base = format!("{dir}/view");
    fs::create_dir_all(&base).unwrap();
    save(&format!("{base}/replay.json"), &dataset);
    save(
        &format!("{base}/summary.json"),
        &json!({"design":des,"arms":sums,"delta":deltas,"section":[n[0],n[1],c]}),
    );
    for (path, data) in [
        ("stations.csv", links),
        ("time.csv", tab),
        ("changes.csv", delta_csv),
    ] {
        fs::write(format!("{base}/{path}"), data).unwrap();
    }
}
fn main() {
    let args: Vec<_> = env::args().collect();
    for city in CITIES {
        let src = format!("{}/{city}/5", args[2]);
        let dir = format!("{}/{city}", args[3]);
        match args[1].as_str() {
            "design" => design(&src, &dir),
            "export" => export(&src, &dir, &format!("{}/{city}/rep1_86400.json", args[4])),
            _ => panic!("design / export"),
        }
    }
}
