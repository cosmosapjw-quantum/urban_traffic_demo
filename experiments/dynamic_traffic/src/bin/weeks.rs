//! Two-arm, event-clock, service demand and routing experiment.
#![recursion_limit = "384"]
#[path = "../../../../crates/metroflow-rust/src/bin/qim_adaptive_growth/full_response.rs"]
mod law;
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs};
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

fn demand(x: f64, cap: usize) -> usize {
    (x.round() as usize).min(cap)
}
fn resident(x: f64, b: f64, cap: usize) -> bool {
    demand(x, cap) == demand(b, cap)
}
fn quota(root: &str, dir: &str, q: usize, school: usize) {
    let mut man = read(&format!("{root}/alt.manifest.json"));
    let mut mm = read(&format!("{root}/alt.mm.json"));
    let cal = &mut man["calendar"];
    let i = a(&cal["targets"])
        .iter()
        .position(|r| cal["labels"][v(&r[0])] == "\"service\"")
        .unwrap();
    assert_eq!(v(&cal["config"][0]), 100000);
    assert!(q + school <= v(&cal["targets"][i][4]));
    cal["targets"][i][3] = json!(q as f64);
    cal["config"][1] = json!((school + q) as f64 / 100000.);
    cal["schedule_identity"] = json!("");
    cal["schedule_identity"] = json!(hash(cal));
    man["static"]["schedule_identity"] = cal["schedule_identity"].clone();
    new_id(&mut man["static"]);
    mm["manifest_static_identity"] = man["static"]["identity"].clone();
    new_id(&mut mm);
    fs::create_dir_all(dir).unwrap();
    save(&format!("{dir}/manifest.json"), &man);
    save(&format!("{dir}/mm.json"), &mm);
}
// Bind each primary and perturbed run to its transit timetable as well as its road network.
fn check_multimodal(mut mm: V, network: &V, spec: &str) {
    let claimed = mm["identity"].clone();
    let id = claimed.as_str().expect("missing multimodal identity");
    new_id(&mut mm);
    assert_eq!(mm["identity"], claimed, "multimodal input changed");
    assert_eq!(
        s(&mm["manifest_static_identity"]),
        s(network),
        "different network"
    );
    let attached: Vec<_> = spec
        .split(';')
        .filter_map(|p| p.strip_prefix("mm="))
        .collect();
    assert_eq!(attached, [id], "run does not identify this timetable");
}
#[test]
fn reject_mismatched_multimodal_inputs() {
    let mut mm = json!({"manifest_static_identity":"n","capacity":60});
    new_id(&mut mm);
    let spec = format!("routing=dynamic;mm={}", s(&mm["identity"]));
    check_multimodal(mm.clone(), &json!("n"), &spec);
    for bad in [String::new(), "mm=other".into(), format!("{spec};{spec}")] {
        assert!(
            std::panic::catch_unwind(|| check_multimodal(mm.clone(), &json!("n"), &bad)).is_err()
        );
    }
    assert!(
        std::panic::catch_unwind(|| check_multimodal(mm.clone(), &json!("other"), &spec)).is_err()
    );
    mm["capacity"] = json!(61);
    assert!(std::panic::catch_unwind(|| check_multimodal(mm, &json!("n"), &spec)).is_err());
}
fn summary(dir: &str, man: &str, root: &str, q: usize, ai: usize) -> V {
    let path = format!("{dir}/run.json");
    let report = read(&path);
    let acc = read(&format!("{dir}/access.json"));
    assert_eq!(report["manifest_sha256"], sha(man));
    assert_eq!(
        report["qim_choice_by_purpose_od"],
        acc["full"]["choice_by_purpose_od"]
    );
    assert_eq!(v(&report["time_s"]), 86400);
    assert_eq!(v(&report["step_s"]), 5);
    assert!(report["route_choice"]["active"].as_bool().unwrap());
    let spec = s(&report["run_spec"]);
    let prefix = man
        .strip_suffix("manifest.json")
        .expect("manifest filename");
    check_multimodal(
        read(&format!("{prefix}mm.json")),
        &read(man)["static"]["identity"],
        spec,
    );
    for tok in [
        "routing=dynamic",
        "adaptive=finite",
        "enroute=on",
        "route_rel=0",
        "route_abs=5",
        "info_latency=60",
    ] {
        assert!(spec.split(';').any(|k| k == tok));
    }
    assert!(!spec.contains("route_spillback=causal"));
    let costs = law::purpose_cost(&acc, "service").unwrap().unwrap();
    let mut req = 0;
    let mut done = 0;
    for row in a(&acc["full"]["choice_by_purpose_od"]) {
        if row[2] == "\"service\"" {
            req += v(&row[3]);
            done += v(&row[4]);
        }
    }
    let desc = read(&format!("{root}/design.json"));
    let b = v(&desc["b"]);
    let k = v(&desc["new"]);
    let st = fs::read_to_string(format!("{root}/view/stations.csv")).unwrap();
    let cross: Vec<i64> = st
        .lines()
        .skip(1)
        .map(|l| l.split(',').nth(8).unwrap().parse().unwrap())
        .collect();
    assert_eq!(cross.len(), k + 1);
    assert_eq!((cross[b], cross[k]), (1, 1));
    let frames = a(&report["state_digests"]);
    assert_eq!(frames.len(), 288);
    let arm = ["base", "alt"][ai];
    let mut tab = String::new();
    let mut out = vec![];
    let mut last = vec![0usize; k + 1];
    let mut entry = last.clone();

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
    let mut sum = json!({"arm":arm,"original":last[b],"bypass":last[k],"forward":fsum,"reverse":revsum,"peak":peak,"peak_t":peak_t,"wait_h":out.last().unwrap()["wait"],"source_h":f(&rd[4])/3600.,"stock_h":(rsum+qsum) as f64/12.,"cycles_frame_sum":locks,"vehicles":veh,"road_time_h":(f(&rd[3])-f(&rd[2]))/3600.,"car":report["car_travel_time_s"],"transit_completed":tr["completed"],"transit_requested":tr["requested"],"transit_time":tr["door_to_door_s"],"gate_holds":report["cycle_guard"]["holds"],"end":frames.last().unwrap()["sha256"],"raw_sha256":sha(&path),"wall_s":report["wall_s"],"manifest_sha256":report["manifest_sha256"],"runner":report["executable_sha256"],"step_s":report["step_s"]});

    assert_eq!(veh["offered"], veh["completed"]);
    assert_eq!(v(&veh["on_road"]) + v(&veh["pending_entry"]), 0);
    let c = &report["route_choice"]["counters"];
    assert!(v(&c["departure_evaluations"]) > 0 && v(&c["enroute_evaluations"]) > 0);
    let more = json!({"demand":q,"requested":tr["requested"],"completed":tr["completed"],"transit_mean":tr["door_to_door_s"]["mean"],"transit_wait":tr["wait_s"]["mean"],"denied":tr["persons_denied_at_least_once"],"offer_h":f(&sum["road_time_h"])-f(&rd[6])/3600.,"vehicles":v(&rd[0]),"vehicle_classes":veh["offered"],"departure":c["departure_switches"],"enroute":c["enroute_switches"],"service_requests":req,"service_completed":done,"cost_s":costs,"route":c,"run_spec":spec});
    sum.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    println!(
        "{} q={} req={} cost={:.10} switch={}/{} via={} W={:.5}",
        dir,
        q,
        req,
        costs,
        c["departure_switches"],
        c["enroute_switches"],
        last[k],
        f(&sum["wait_h"])
    );
    fs::write(format!("{dir}/rows.csv"), tab).unwrap();
    save(&format!("{dir}/summary.json"), &sum);
    json!({"summary":sum,"frames":out})
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let root = &args[1];
    let wd = &args[2];
    let dest = &args[3];
    let cap_steps: usize = args.get(5).map(|x| x.parse().unwrap()).unwrap_or(120);
    fs::create_dir_all(dest).unwrap();
    let before = read(&format!("{root}/source/manifest.json"));
    let after = read(&format!("{root}/alt.manifest.json"));
    assert_eq!(before["calendar"], after["calendar"]);
    let c = &before["calendar"];
    let quota_of = |name: &str| {
        a(&c["targets"])
            .iter()
            .find(|r| c["labels"][v(&r[0])] == name)
            .map(|r| v(&r[3]))
            .unwrap_or(0)
    };
    let school = quota_of("\"school\"");
    let q0 = quota_of("\"service\"");
    let cap = 40000 - school;
    let pop = 100000.;
    assert!(q0 == 15000 || q0 == 40000);
    if args[4] == "probe" {
        let q: usize = args[5].parse().unwrap();
        let folder = format!("{wd}/B{q}");
        if !std::path::Path::new(&format!("{folder}/run.json")).exists() {
            quota(root, &folder, q, school);
            return;
        }
        let z = summary(&folder, &format!("{folder}/manifest.json"), root, q, 1);
        let ctr = read(&format!("{wd}/A0/summary.json"));
        let ref0 = read(&format!("{wd}/B0/summary.json"));
        let params = law::fit_params(q0 as f64 / pop, f(&ctr["cost_s"]), 0., 0.5).unwrap();
        let c1 = f(&z["summary"]["cost_s"]);
        let target = pop * law::service_propensity(c1, &params).unwrap();
        let updated = 0.5 * (q as f64 + target);
        let sub = json!({"quota":q,"goal":target,"next_latent":updated,"next_quota":demand(updated,cap),"service_cost_delta":c1-f(&ref0["cost_s"]),"delta_vehicles":f(&z["summary"]["vehicles"])-f(&ref0["vehicles"]),"response":z["summary"]});
        save(&format!("{dest}/probe_{q}.json"), &sub);
        return;
    }
    let offset: f64 = args[4].parse().unwrap();
    let base = summary(
        &format!("{wd}/A0"),
        &format!("{root}/source/manifest.json"),
        root,
        q0,
        0,
    );
    let anchor = f(&base["summary"]["cost_s"]);
    let mut params = law::fit_params(q0 as f64 / pop, anchor, 0., 0.5).unwrap();
    params.theta_s = offset / 3f64.ln();
    let mut x = q0 as f64;
    let mut history = vec![];
    let mut rates = vec![];
    let mut status = "open";
    let mut period = 0usize;
    let mut first = None;
    let mut data = BTreeMap::new();
    let mut csv=String::from("week,arm,latent,target,quota,cost_s,requested_service,completed_service,original,via,forward,reverse,vehicles,depart_switch,enroute_switch,wait_h,offer_h,road_time_h,transit_mean_s,transit_completed,transit_requested,denied,day_source\n");
    let mut saved = Vec::<(usize, f64, f64)>::new();
    for week in 0..=cap_steps {
        let q = demand(x, cap);
        let novel = !data.contains_key(&q);
        let sub = if q == q0 {
            "B0".into()
        } else {
            format!("B{q}")
        };
        let dir = format!("{wd}/{sub}");
        if novel {
            if !std::path::Path::new(&format!("{dir}/run.json")).exists() {
                assert_ne!(q, q0);
                quota(root, &dir, q, school);
                fs::write(format!("{dest}/next"), format!("{sub}\n")).unwrap();
                println!("NEXT {sub} week={week}");
                return;
            }
            let man = if q == q0 {
                format!("{root}/alt.manifest.json")
            } else {
                format!("{dir}/manifest.json")
            };
            let day = summary(&dir, &man, root, q, 1);
            assert_eq!(day["summary"]["runner"], base["summary"]["runner"]);
            data.insert(q, day);
        }
        let alt = &data[&q];
        let cost = f(&alt["summary"]["cost_s"]);
        let g = pop * law::service_propensity(cost, &params).unwrap();
        let xnext = pop * law::update_rate(x / pop, Some(cost), &params).unwrap();
        assert!((xnext - (x + g) * 0.5).abs() < 1e-8);
        let mut pair = vec![];
        for (i, (src, want, target, source)) in [
            (&base, q0 as f64, q0 as f64, "A0"),
            (alt, x, g, sub.as_str()),
        ]
        .iter()
        .enumerate()
        {
            let mut z = src["summary"].clone();
            z["latent"] = json!(want);
            z["target"] = json!(target);
            let mut row = vec![week.to_string(), ["A", "B"][i].to_string()];
            for key in [
                "latent",
                "target",
                "demand",
                "cost_s",
                "service_requests",
                "service_completed",
                "original",
                "bypass",
                "forward",
                "reverse",
                "vehicles",
                "departure",
                "enroute",
                "wait_h",
                "offer_h",
                "road_time_h",
                "transit_mean",
                "completed",
                "requested",
                "denied",
            ] {
                row.push(z[key].to_string());
            }
            row.push(source.to_string());
            csv.push_str(&row.join(","));
            csv.push('\n');
            let mut arm = json!({"summary":z});
            if week == 0 || (i == 1 && novel) {
                arm["frames"] = src["frames"].clone();
            }
            pair.push(arm);
        }
        let deltas: Vec<_> = (0..288)
            .map(|j| v(&alt["frames"][j]["exit"]) as i64 - v(&base["frames"][j]["exit"]) as i64)
            .collect();
        let invariant = resident(x, g, cap);
        history.push(json!({"week":week,"arms":pair,"delta_exits":deltas,"invariant":invariant}));
        rates.push(json!({"week":week,"x":x,"quota":q,"target":g,"next":xnext,"cost_s":cost,"invariant":invariant,"source":sub}));
        saved.push((q, x, g));
        if invariant {
            if first.is_none() {
                first = Some(week);
            }
            if (g - x).abs() < 1e-5 && week >= 3 {
                status = "fixed";
                break;
            }
        } else {
            for p in 2..=saved.len() / 2 {
                let block = &saved[saved.len() - p..];
                let prev = &saved[saved.len() - 2 * p..saved.len() - p];
                if !block.iter().zip(prev.iter()).all(|(r, s)| r.0 == s.0) {
                    continue;
                }
                let mut y = block.iter().fold(0., |u, (_, _, b)| 0.5 * (u + b))
                    / (1. - 2f64.powi(-(p as i32)));
                let mut good = true;
                let mut converged = true;
                for (k, u, b) in block {
                    good &= demand(y, cap) == *k;
                    converged &= (*u - y).abs() < 1e-5;
                    y = (y + b) * 0.5;
                }
                if good && converged {
                    status = "cycle";
                    period = p;
                    break;
                }
            }
            if period > 0 {
                break;
            }
        }
        x = xnext;
    }
    let cert = json!({"status":status,"cycle":period,"first_invariant_week":first,"offset_s":offset,"rate_law":params,"capacity":cap,"base_quota":q0,"n_adaptive_days":data.len()+1,"rates":rates});
    save(&format!("{dest}/certificate.json"), &cert);
    let packet = json!({"periods":history,"status":status,"cycle":period,"certificate":cert});
    save(&format!("{dest}/dynamic.json"), &packet);
    fs::write(format!("{dest}/weekly.csv"), csv).unwrap();
    fs::write(format!("{dest}/next"), "").unwrap();
    println!(
        "{} {} final {} first invariant {:?}, last {:?}",
        root,
        offset,
        status,
        first,
        saved.last()
    );
}
#[test]
fn test_discrete() {
    assert_eq!(demand(14999.5, 35000), 15000);
    assert_eq!(demand(15000.5, 35000), 15001);
    assert!(!resident(15000., 15000.6, 35000));
    assert!(resident(40000., 42000., 40000));
}
// Independent service_cost implementation from the original transfer module.
#[cfg(test)]
mod transfer {
    use serde_json::Value;
    type R<T> = Result<T, String>;
    fn num(v: &Value) -> R<f64> {
        v.as_f64()
            .filter(|x| *x >= 0.)
            .ok_or("bad cost".to_string())
    }
    fn require(b: bool, m: &str) -> R<()> {
        if b {
            Ok(())
        } else {
            Err(m.to_owned())
        }
    }
    pub fn service_cost(acc: &Value) -> R<Option<f64>> {
        let mut n = 0.;
        let mut c = 0.;
        for r in acc["full"]["choice_by_purpose_od"]
            .as_array()
            .ok_or("missing OD choice ledger")?
        {
            if r[2] != "\"service\"" {
                continue;
            }
            let req = num(&r[3])?;
            let done = num(&r[4])?;
            let cost = num(&r[5])?;
            require(
                req.fract() == 0.
                    && done.fract() == 0.
                    && done <= req
                    && cost <= done * 86400. + 1e-7,
                "invalid service observation",
            )?;
            n += req;
            c += cost + (req - done) * 86400.;
        }
        Ok(if n > 0. { Some(c / n) } else { None })
    }
}
