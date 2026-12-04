//! Two-step independent sector dynamics, fixed housing/support and actual lagged observations.
use super::super::{allocation, Candidate};
use super::*;
const LOCK_PATH: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_dynamic_20261203/checkpoint_sources.json"
));
const P: f64 = 106000.;
type Stock = BTreeMap<String, f64>;
fn map(e: &Value, k: &str) -> R<Stock> {
    Ok(serde_json::from_value(e[k].clone())?)
}
fn sum(s: &Stock) -> f64 {
    s.values().sum()
}
fn economic_binding(e: &Value, source: &Source, snap: &Value) -> R<()> {
    let mut copy = e.clone();
    let id = seal(&mut copy, "identity")?;
    require(
        e["identity"] == id
            && e["physical_job_snapshot"] == snap["identity"]
            && e["population"].as_f64() == Some(P),
        "economic identity",
    )?;
    let j = map(e, "jobs_by_block")?;
    let s = map(e, "service_opportunities_by_block")?;
    let h = map(e, "freight_attraction_index_by_block")?;
    let c = &source.m["calendar"];
    require(
        j == stock_map(c, "work")?
            && s == stock_map(c, "school")?
            && s == stock_map(c, "service")?
            && j.keys().eq(s.keys())
            && j.keys().eq(h.keys())
            && h.values().all(|v| v.is_finite() && *v > 0.),
        "separate stock binding",
    )?;
    require(
        sum(&j) == num(&e["job_stock"])?
            && sum(&s) == num(&e["service_stock"])?
            && sum(&h) == num(&e["freight_index"])?,
        "sector sums",
    )?;
    let hsum = sum(&h);
    let f = num(&e["freight_declared_kg"])?;
    let f0 = map(e, "freight_declared_kg_by_block")?;
    let mut fr = Stock::new();
    for row in c["freight"].as_array().ok_or("freight")? {
        let b = block_label(c, &row[1])?;
        require(
            string(&row[0])? == format!("freight:{b}") && fr.insert(b, num(&row[2])?).is_none(),
            "freight identity",
        )?;
    }
    require(
        fr == f0
            && fr.keys().eq(h.keys())
            && (sum(&fr) - f).abs() <= 1e-7
            && fr.iter().all(|(b, v)| (*v - f * h[b] / hsum).abs() <= 1e-9),
        "freight declaration binding",
    )?;
    let actual = stocks(snap)?;
    require(
        actual.values().map(|x| x.2).sum::<u64>() == P as u64
            && actual.iter().filter(|(_, x)| x.0 > 0).count() == j.len()
            && j.iter()
                .all(|(b, v)| actual.get(b).is_some_and(|x| x.0 as f64 == *v)),
        "physical job binding",
    )?;
    Ok(())
}
fn service_invest(source: &Source, s: &Stock, initial: &Stock, active: bool) -> R<(Stock, Value)> {
    require(
        s.keys().eq(initial.keys())
            && s.iter().all(|(k, v)| {
                *v >= initial[k]
                    && *v <= initial[k] + 200.
                    && v.fract() == 0.
                    && initial[k].fract() == 0.
            })
            && sum(s) <= 44000.,
        "service stock domain",
    )?;
    let mut obs = BTreeMap::<String, (u64, u64)>::new();
    for x in source.access["full"]["choice_by_purpose_od"]
        .as_array()
        .ok_or("purpose OD")?
    {
        if x[2] != "\"service\"" {
            continue;
        }
        let k = string(&x[1])?.to_owned();
        let n = integer(&x[3])?;
        let c = integer(&x[4])?;
        require(
            s.contains_key(&k) && n > 0 && c <= n,
            "service observed support",
        )?;
        let a = obs.entry(k).or_default();
        a.0 = a.0.checked_add(n).ok_or("service requests overflow")?;
        a.1 = a.1.checked_add(c).ok_or("service completions overflow")?;
    }
    let candidates: Vec<_> = s
        .iter()
        .filter_map(|(k, v)| {
            let (n, c) = obs.get(k).copied().unwrap_or((0, 0));
            let cap = ((initial[k] + 200. - v) as u64).min(100);
            (cap > 0 && n > 0).then(|| Candidate {
                id: k.clone(),
                cap,
                requested: n,
                completed: c,
            })
        })
        .collect();
    let cap = candidates.iter().map(|x| x.cap).sum::<u64>();
    let budget = if active {
        500u64.min(44000 - (sum(s) as u64)).min(cap)
    } else {
        0
    };
    let idx: BTreeMap<_, _> = candidates
        .iter()
        .map(|x| (x.id.clone(), x.clone()))
        .collect();
    let add = allocation(candidates, budget)?;
    let mut next = s.clone();
    let mut projects = vec![];
    for (b, d) in add {
        *next.get_mut(&b).ok_or("service candidate disappeared")? += d as f64;
        let c = &idx[&b];
        projects.push(json!({"block":b,"added":d,"requested":c.requested,"completed":c.completed,"local_limit":c.cap}));
    }
    require(sum(&next) == sum(s) + budget as f64, "service budget")?;
    Ok((
        next,
        json!({"added":budget,"projects":projects,"eligible_slot_budget":cap,"synthetic_cap":"initial+200 per site; total44000"}),
    ))
}
fn freight_step(
    f: f64,
    requested: f64,
    delivered: f64,
    delay: f64,
    active: bool,
) -> R<(f64, Value)> {
    require(
        f.is_finite()
            && (1000.0..=21000.0).contains(&f)
            && f.fract() == 0.
            && requested.is_finite()
            && requested > 0.
            && delivered.is_finite()
            && delivered >= 0.
            && delivered <= requested + 1e-7
            && delay.is_finite()
            && delay >= 0.,
        "freight domain",
    )?;
    let ratio = (delivered / requested).min(1.);
    let gate = ratio >= 0.99 && delay <= 3600.;
    let next = if active && gate {
        (f + 10000.).min(21000.)
    } else {
        f
    };
    Ok((
        next,
        json!({"before_kg":f,"after_kg":next,"added_kg":next-f,"prior_realized_requested_kg":requested,
        "prior_delivered_kg":delivered,"prior_delivery_ratio":ratio,"prior_mean_delay_s":delay,
        "delivery_margin":ratio-0.99,"delay_margin_s":3600.-delay,"gate":gate,"active":active}),
    ))
}
fn lift(
    joint: &Value,
    fresh: &Value,
    j: &Stock,
    s: &Stock,
    h: &Stock,
    f: f64,
    rate: f64,
) -> R<(Value, Value)> {
    // Bind the job snapshot prepared by the original generator. The learned
    // factor declaration remains authoritative for modes/profiles/return laws.
    require(
        stock_map(&fresh["calendar"], "work")? == *j
            && fresh["calendar"]["labels"] == joint["calendar"]["labels"],
        "prepared job stock or label registry",
    )?;
    let mut oldst = joint["static"].clone();
    let mut newst = fresh["static"].clone();
    for k in ["activities", "intrazonal_laws"] {
        require(
            transfer::law_roundoff(&oldst[k], &newst[k]),
            "geometry law changed",
        )?;
        newst[k] = oldst[k].clone();
    }
    for k in ["identity", "schedule_identity", "city_identity"] {
        oldst.as_object_mut().ok_or("old static")?.remove(k);
        newst.as_object_mut().ok_or("new static")?.remove(k);
    }
    require(oldst == newst, "static geometry changed")?;
    let mut m = joint.clone();
    m["calendar"]["city_identity"] = fresh["calendar"]["city_identity"].clone();
    m["static"]["city_identity"] = fresh["static"]["city_identity"].clone();
    let c = &joint["calendar"];
    require(
        num(&c["config"][0])? == P && num(&c["config"][2])? == 0. && rate >= 0.075 && rate <= 0.225,
        "population/rate domain",
    )?;
    let w = (P / 2.).min(sum(j));
    let school = 0.25 * (0.2 * P).min(sum(s));
    let requested = (P * rate).round();
    let d = requested.min(sum(s) - school);
    require(
        w.fract() == 0.
            && school.fract() == 0.
            && d.fract() == 0.
            && P / 2. + school + requested <= P
            && w + school + d <= P,
        "integer quotas",
    )?;
    let mut targets = c["targets"].as_array().ok_or("targets")?.clone();
    let mut changes = BTreeMap::<u64, BTreeMap<u64, (f64, f64)>>::new();
    for t in &mut targets {
        let g = purpose_label(c, &t[0])?;
        let gid = integer(&t[0])?;
        let stocks = if g == "work" {
            j
        } else if g == "school" || g == "service" {
            s
        } else {
            return Err("unknown purpose".into());
        };
        let old = stock_map(c, &g)?;
        require(
            old.keys().eq(stocks.keys()) && old.iter().all(|(k, v)| stocks[k] >= *v),
            "monotone fixed stock",
        )?;
        let mut deltas = BTreeMap::new();
        for r in t[6].as_array_mut().ok_or("target stock")? {
            let b = block_label(c, &r[0])?;
            let a = num(&r[1])?;
            let n = stocks[&b];
            require(
                a == old[&b] && deltas.insert(integer(&r[0])?, (a, n)).is_none(),
                "stock mapping",
            )?;
            r[1] = json!(n);
        }
        require(
            deltas.len() == stocks.len() && changes.insert(gid, deltas).is_none(),
            "purpose mapping",
        )?;
        t[4] = json!(sum(stocks));
        t[3] = json!(match g.as_str() {
            "work" => w,
            "school" => school,
            _ => d,
        });
    }
    let mut choices = c["destination_choice"].as_array().ok_or("choices")?.clone();
    let mut max_residual: f64 = 0.;
    let mut seen = BTreeSet::new();
    for row in &mut choices {
        let g = integer(&row[1])?;
        let home = integer(&row[0])?;
        require(seen.insert((home, g)), "duplicate choice row")?;
        let stock = changes.get(&g).ok_or("choice purpose")?;
        let mut seen_dest = BTreeSet::new();
        let (mut oldsum, mut newsum, mut oldw, mut neww) = (0., 0., 0., 0.);
        for r in row[2].as_array_mut().ok_or("choice weights")? {
            let k = integer(&r[0])?;
            let (a, b) = *stock.get(&k).ok_or("choice destination")?;
            let v = num(&r[1])?;
            let nv = v + (b - a);
            require(
                a > 0. && v > 0. && nv.is_finite() && nv > 0. && seen_dest.insert(k),
                "positive sparse row",
            )?;
            oldsum += a;
            newsum += b;
            oldw += v;
            neww += nv;
            r[1] = json!(nv);
        }
        require(
            (oldw - oldsum).abs() <= 1e-12 * oldsum && (neww - newsum).abs() <= 1e-12 * newsum,
            "sparse row normalization",
        )?;
        max_residual = max_residual.max((neww - newsum).abs());
    }
    let mut homes = c["homes"].as_array().ok_or("homes")?.clone();
    let stationary = usize::from(P / 2. + school + requested < P - 1e-8)
        + usize::from(P / 2. > w + 1e-8)
        + usize::from(requested > d + 1e-8);
    for row in &mut homes {
        row[2] = json!(stationary);
    }
    let mut freight = c["freight"].as_array().ok_or("freight")?.clone();
    let mut cargo = Stock::new();
    let hsum = sum(h);
    for r in &mut freight {
        let b = block_label(c, &r[1])?;
        let v = f * (*h.get(&b).ok_or("freight attraction")?) / hsum;
        require(
            v.is_finite() && v > 0. && cargo.insert(b, v).is_none(),
            "freight support",
        )?;
        r[2] = json!(v);
    }
    require(
        cargo.keys().eq(h.keys()) && (sum(&cargo) - f).abs() <= 1e-7,
        "freight mass",
    )?;
    m["calendar"]["targets"] = json!(targets);
    m["calendar"]["destination_choice"] = json!(choices);
    m["calendar"]["homes"] = json!(homes);
    m["calendar"]["freight"] = json!(freight);
    m["calendar"]["config"][1] = json!((school + requested) / P);
    let t0 = transfer::excess(joint)?;
    let t1 = transfer::excess(&m)?;
    require(
        sum(j) <= P / 2.
            && num(&target(c, "work")?[3])? == num(&target(c, "work")?[4])?
            && (t1 - t0).abs() <= 1e-10 * w,
        "saturated surplus equality",
    )?;
    Ok((
        m,
        json!({"T_old":t0,"T_new":t1,"work":w,"school":school,"service":d,
        "service_requested":requested,"service_cap_loss":requested-d,"rate_after":rate,
        "max_sparse_row_residual":max_residual,"cargo_by_block":cargo}),
    ))
}
struct Context<'a> {
    root: &'a Path,
    matrix: &'a Matrix,
    case: &'a Case,
    runner: &'a Runner,
    cp: &'a Path,
    base: &'a Value,
    initial_service: &'a Stock,
    anchor: f64,
    initial_rate: f64,
}
fn freight_observation(day: &Value) -> R<Value> {
    let spec = string(&day["run_spec"])?;
    require(
        spec.contains(";replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;"),
        "fixed freight policy",
    )?;
    let fr = &day["freight"];
    let plan = &fr["plan"];
    let req = num(&day["cargo_kg"]["requested"])?;
    let del = num(&day["cargo_kg"]["delivered"])?;
    let cap = 2000.;
    let tol = 1e-7;
    let load = num(&plan["max_truck_load_kg"])?;
    let trucks = integer(&plan["trucks"])?;
    let dispatch = integer(&fr["trucks_dispatched"])?;
    let completed = integer(&fr["trucks_completed"])?;
    let consignments = integer(&fr["consignments"])?;
    let offered = integer(&day["vehicles"]["offered"][1])?;
    require(
        plan["policy"] == "consolidated-depot-tours"
            && req > 0.
            && del <= req + tol
            && (num(&plan["cargo_kg"])? - req).abs() <= tol
            && load > 0.
            && load <= cap + tol
            && req <= cap * trucks as f64 + tol
            && completed <= dispatch
            && dispatch <= trucks
            && integer(&fr["consignments_delivered"])? <= consignments
            && integer(&plan["consignments"])? == consignments
            && integer(&day["vehicles"]["completed"][1])? <= offered
            && offered <= integer(&plan["legs"])?
            && integer(&fr["truck_legs_on_road_or_pending"])? <= offered,
        "observed freight capacity or mass ledger",
    )?;

    let mut met = json!({});
    met["cargo_requested_kg"] = day["cargo_kg"]["requested"].clone();
    met["cargo_delivered_kg"] = day["cargo_kg"]["delivered"].clone();
    met["freight_legs"] = day["vehicles"]["offered"][1].clone();
    met["freight_trucks"] = day["freight"]["trucks_dispatched"].clone();
    met["freight_consignment_mean_s"] =
        day["freight"]["consignment_delivery_delay_s"]["mean"].clone();
    met["freight_max_load_kg"] = day["freight"]["plan"]["max_truck_load_kg"].clone();
    Ok(met)
}
fn full_metrics(s: &Source) -> R<Value> {
    let p = purpose_observations(s)?;
    let mut met = metrics(s)?;
    for g in PURPOSES {
        for k in [
            "requested",
            "completed",
            "completion_fraction",
            "full_denominator_cost_s",
            "requested_weighted_destination_coverage",
        ] {
            met[format!("{g}_{k}")] = p[g][k].clone();
        }
    }
    for k in ["unfinished", "unsupported", "stranded"] {
        require(num(&met[k])? == 0., "outward fate incomplete")?;
    }
    met.as_object_mut().ok_or("metric object")?.extend(
        freight_observation(&s.day)?
            .as_object()
            .ok_or("freight metric object")?
            .clone(),
    );
    Ok(met)
}
fn branch(ctx: &Context<'_>, out: &Path, mask: usize) -> R<Value> {
    fs::create_dir(out)?;
    let b = mask & 1 != 0;
    let f = mask & 2 != 0;
    let mut prior = ctx.cp.to_owned();
    let mut src = Source::read(&prior, ctx.runner, &ctx.case.id)?;
    let mut economic = read(&prior.join("economic.json"))?;
    let mut snap = read(&prior.join("snapshot.json"))?;
    let mut state: State = serde_json::from_value(read(&prior.join("state.json"))?)?;
    let mut latent = ctx.initial_rate;
    economic_binding(&economic, &src, &snap)?;
    let mut rows = vec![
        json!({"epoch":9,"metrics":full_metrics(&src)?,"job_stock":economic["job_stock"],"service_stock":economic["service_stock"],"freight_declared_kg":economic["freight_declared_kg"],"rate_after":latent}),
    ];
    let mut history = vec![];
    let mut failure = None;
    for epoch in [10u32, 11] {
        let ep = out.join(format!("epoch_{epoch}"));
        let result = (|| -> R<(Source, Value, Value, State, Value)> {
            src.unchanged()?;
            economic_binding(&economic, &src, &snap)?;
            let old_mm_key = if epoch == 10 {
                "q04_sector_choice"
            } else {
                "q04_dynamic_choice"
            };
            require(
                src.mm[old_mm_key]["economic_sha256"] == file_sha(&prior.join("economic.json"))?
                    && src.mm[old_mm_key]["economic_identity"] == economic["identity"],
                "prior economic binding",
            )?;
            fs::create_dir(&ep)?;
            let joint = ep.join("joint");
            ctx.runner.launch(
                UPDATE,
                &[
                    "joint".into(),
                    path(&prior.join("balanced/manifest.json"))?,
                    path(&prior.join("balanced/mm.json"))?,
                    path(&prior.join("day/access_0.json"))?,
                    path(&prior.join("day/day.json"))?,
                    "7200".into(),
                    path(&joint)?,
                ],
                &ep.join("joint"),
                None,
            )?;
            let jm = read(&joint.join("manifest.json"))?;
            let jmm = read(&joint.join("mm.json"))?;
            identity(&jm, &jmm)?;
            let ju = read(&joint.join("update.json"))?;
            require(
                ju["prior_manifest_sha256"] == src.hash["manifest_sha256"]
                    && ju["prior_day_sha256"] == src.hash["day_sha256"]
                    && ju["policy"]["prior_access_sha256"] == src.hash["access_sha256"]
                    && ju["next_mm_identity"] == jmm["identity"],
                "joint source binding",
            )?;
            let (ns, ji) = invest(&src, &snap, b)?;
            let jobs: Stock = stocks(&ns)?
                .into_iter()
                .filter(|(_, v)| v.0 > 0)
                .map(|(k, v)| (k, v.0 as f64))
                .collect();
            let old_s = map(&economic, "service_opportunities_by_block")?;
            let (s, si) = service_invest(&src, &old_s, ctx.initial_service, b)?;
            let h = map(&economic, "freight_attraction_index_by_block")?;
            let (total_f, fi) = freight_step(
                num(&economic["freight_declared_kg"])?,
                num(&src.day["cargo_kg"]["requested"])?,
                num(&src.day["cargo_kg"]["delivered"])?,
                num(&src.day["freight"]["consignment_delivery_delay_s"]["mean"])?,
                f,
            )?;
            let c = transfer::service_cost(&src.access)?.ok_or("service cost")?;
            let nr = transfer::rate(latent, 0.15, Some(c), ctx.anchor);
            let (fresh, prep) = prepare_snapshot(ns.clone(), ctx.case, ctx.matrix, 5.)
                .map_err(|e| e.to_string())?;
            let (mut m, report) = lift(&jm, &fresh, &jobs, &s, &h, total_f, nr)?;
            let mut next = state.clone();
            next.epoch = epoch;
            next.time_s += 604800.;
            next.config.increment = 0;
            next.last_projects.clear();
            next.city_identity = string(&ns["identity"])?.to_owned();
            next.services.push("arterial-high".into());
            let mut econ = json!({"schema":"q04_dynamic_economic_v1","identity":"","epoch":epoch,"mask":mask,
                "physical_job_snapshot":ns["identity"],"population":106000,"jobs_by_block":jobs,"service_opportunities_by_block":s,
                "freight_attraction_index_by_block":h,"freight_declared_kg_by_block":report["cargo_by_block"],
                "job_stock":sum(&jobs),"service_stock":sum(&s),"freight_index":sum(&h),"freight_declared_kg":total_f,
                "parent_economic_identity":economic["identity"],"prior":src.hash,"scope":"fixed support; jobs physical; service cap synthetic; freight mass stress"});
            seal(&mut econ, "identity")?;
            write(&ep.join("economic.json"), &econ)?;
            let growth = json!({"status":"APPLIED","growth_model":"q04_sector_path_v1","epoch":epoch,
                "city_identity":state.city_identity,"next_city_identity":next.city_identity,"decided_at_s":next.time_s,
                "observed_day":[state.time_s,state.time_s+86400.],"population_after":106000,"increment":0,"pending":next.pending,
                "job_investment":ji,"service_investment":si,"freight_response":fi,"economic_identity":econ["identity"],
                "prior":src.hash,"preparation":prep});
            next.chain.push(growth.clone());
            write(&ep.join("growth.json"), &growth)?;
            let mut mm = prepare_lineage(
                ctx.root,
                ctx.matrix,
                ctx.case,
                &fresh,
                Service::parse("arterial-high").map_err(|e| e.to_string())?,
                false,
                Some((&json!({"chain":next.chain}), ctx.base)),
            )
            .map_err(|e| e.to_string())?;
            same_supply(&src.mm, &mm)?;
            mm["q04_dynamic_choice"] = json!({"schema":"q04_dynamic_choice_v1","prior":src.hash,
                "economic_identity":econ["identity"],"economic_sha256":file_sha(&ep.join("economic.json"))?,
                "joint_manifest_sha256":file_sha(&joint.join("manifest.json"))?,"reference_cost_s":ctx.anchor,"prior_cost_s":c,"transfer":report});
            reseal(&mut m, &mut mm)?;
            identity(&m, &mm)?;
            let prop = ep.join("proposal");
            fs::create_dir(&prop)?;
            write(&prop.join("manifest.json"), &m)?;
            write(&prop.join("mm.json"), &mm)?;
            let bal = ep.join("balanced");
            ctx.runner.launch(
                BALANCE,
                &[
                    "balance".into(),
                    path(&prop.join("manifest.json"))?,
                    path(&prop.join("mm.json"))?,
                    path(&bal)?,
                ],
                &ep.join("balance"),
                None,
            )?;
            let bm = read(&bal.join("manifest.json"))?;
            let bmm = read(&bal.join("mm.json"))?;
            identity(&bm, &bmm)?;
            capacity_only(&m, &bm)?;
            let cert = read(&bal.join("update.json"))?;
            let pol = &cert["policy"];
            let tol = num(&pol["absolute_tolerance_persons"])?;
            let t = num(&report["T_new"])?;
            require(
                pol["prior_manifest_sha256"] == file_sha(&prop.join("manifest.json"))?
                    && pol["prior_sidecar_sha256"] == file_sha(&prop.join("mm.json"))?
                    && cert["next_mm_identity"] == bmm["identity"]
                    && pol == &bmm["work_capacity_choice"]
                    && bmm["q04_dynamic_choice"] == mm["q04_dynamic_choice"]
                    && tol == 1e-10 * num(&report["work"])?
                    && (num(&pol["minimum_moved_persons"])? - t).abs() <= tol
                    && (num(&pol["measured_l1_persons"])? - 2. * t).abs() <= tol
                    && transfer::excess(&bm)? <= tol,
                "balance certificate",
            )?;
            let exec = ctx.runner.day(
                &bal.join("manifest.json"),
                &bal.join("mm.json"),
                &ep.join("day"),
                86400,
                true,
            )?;
            let observed = Source::read(&ep, ctx.runner, &ctx.case.id)?;
            economic_binding(&econ, &observed, &ns)?;
            require(
                observed.mm["q04_dynamic_choice"]["economic_sha256"]
                    == file_sha(&ep.join("economic.json"))?
                    && spec_without_mm(string(&observed.day["run_spec"])?) == state.run_spec,
                "new economic observation",
            )?;
            observed.bind_state(&mut next)?;
            require(
                serde_json::to_value(&next.stocks)? == serde_json::to_value(&state.stocks)?
                    && next.requested_inmigrants == state.requested_inmigrants,
                "housing frozen",
            )?;
            write(&ep.join("state.json"), &serde_json::to_value(&next)?)?;
            write(&ep.join("snapshot.json"), &ns)?;
            src.unchanged()?;
            let rec = json!({"passed":true,"epoch":epoch,"mask":mask,"prior":src.hash,"next":observed.hash,"economic_identity":econ["identity"],
                "economic_sha256":file_sha(&ep.join("economic.json"))?,"job_investment":ji,"service_investment":si,"freight_response":fi,
                "rate_before":latent,"rate_after":nr,"reference_cost_s":ctx.anchor,"prior_cost_s":c,"report":report,
                "capacity":pol,"metrics":full_metrics(&observed)?,"purpose_observations":purpose_observations(&observed)?,"execution":exec});
            write(&ep.join("receipt.json"), &rec)?;
            Ok((observed, econ, ns, next, rec))
        })();
        match result {
            Ok((s, e, sn, st, rec)) => {
                latent = num(&rec["rate_after"])?;
                let row = json!({"epoch":epoch,"metrics":rec["metrics"],"job_stock":e["job_stock"],"service_stock":e["service_stock"],"freight_declared_kg":e["freight_declared_kg"],"rate_after":latent});
                println!("{}", json!({"mask":mask,"observation":row}));
                rows.push(row);
                history.push(rec);
                src = s;
                economic = e;
                snap = sn;
                state = st;
                prior = ep;
            }
            Err(e) => {
                failure = Some(json!({"epoch":epoch,"error":e.to_string()}));
                break;
            }
        }
    }
    let result = json!({"mask":mask,"passed":history.len()==2,"observations":rows,"history":history,"failure":failure});
    write(&out.join("trajectory.json"), &result)?;
    Ok(result)
}
pub(super) fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, out] = a else {
        return Err("adaptive-sector-path ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK_PATH)?;
    for (k, v) in lock["files"].as_object().ok_or("lock files")? {
        require(
            file_sha(&cp.join(k))? == string(v)?,
            &format!("checkpoint hash {k}"),
        )?;
    }
    let runner = Runner::new(Path::new(bins))?;
    for (k, v) in &runner.hashes {
        require(v == string(&lock["bins"][k])?, "helper identity")?;
    }
    let (matrix, _) = Matrix::load(Path::new(matrix_p))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == "valley_weekday_s7")
        .ok_or("Valley")?;
    let source = Source::read(&cp, &runner, &case.id)?;
    let rec = read(&cp.join("receipt.json"))?;
    let camp = read(&cp.join("campaign.json"))?;
    let original = read(&root.join("artifacts/qim_q04_sector_20261203/campaign.json"))?;
    let parity = read(&cp.join("reviewed_parity.json"))?;
    require(
        camp["passed"] == true
            && camp["arms"][7] == rec
            && rec["next"] == source.hash
            && camp["contrasts"] == original["contrasts"]
            && parity["passed"] == true
            && parity
                == read(&root.join("artifacts/qim_q04_sector_20261203/reviewed_parity.json"))?,
        "source campaign binding",
    )?;
    let state: State = serde_json::from_value(read(&cp.join("state.json"))?)?;
    let e = read(&cp.join("economic.json"))?;
    let snap = read(&cp.join("snapshot.json"))?;
    economic_binding(&e, &source, &snap)?;
    require(
        state.epoch == 9
            && state.pending == 0
            && state.city_identity == string(&snap["identity"])?
            && state.mm_identity == string(&source.mm["identity"])?
            && e["epoch"] == 9
            && e["job_stock"] == 43000
            && e["service_stock"] == 43000
            && e["freight_declared_kg"] == 1000,
        "initial economic checkpoint",
    )?;
    let initial_service = map(&e, "service_opportunities_by_block")?;
    let base = read(&cp.join("baseline_manifest.json"))?;
    let anchor = num(&camp["reference_cost_s"])?;
    let initial_rate = num(&camp["next_rate"])?;
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let ctx = Context {
        root: &root,
        matrix: &matrix,
        case,
        runner: &runner,
        cp: &cp,
        base: &base,
        initial_service: &initial_service,
        anchor,
        initial_rate,
    };
    let start = Instant::now();
    let mut arms = vec![];
    for lo in [0usize, 2] {
        let pair = std::thread::scope(|s| {
            let mut handles = vec![];
            for mask in lo..lo + 2 {
                let c = &ctx;
                let d = out.join(format!("arm_{mask}"));
                handles
                    .push(s.spawn(move || (mask, branch(c, &d, mask).map_err(|e| e.to_string()))));
            }
            handles.into_iter().map(|x| x.join()).collect::<Vec<_>>()
        });
        for row in pair {
            let (mask, result) = row.map_err(|_| "branch panic")?;
            arms.push(result.unwrap_or_else(
                |e| json!({"mask":mask,"passed":false,"failure":{"error":e},"observations":[]}),
            ));
        }
    }
    let complete = arms.iter().all(|x| x["passed"] == true);
    let mut contrasts = vec![];
    // Only form contrasts on complete common observed epochs.
    for epoch in 10..=11 {
        let i = epoch - 9;
        if !arms
            .iter()
            .all(|a| a["observations"].as_array().is_some_and(|x| x.len() > i))
        {
            break;
        }
        let mut effects = BTreeMap::new();
        for k in [
            "requested",
            "completed",
            "unreachable",
            "road_wait_vehicle_s",
            "service_cost_s",
            "cargo_requested_kg",
            "cargo_delivered_kg",
            "freight_trucks",
            "freight_legs",
            "freight_consignment_mean_s",
        ] {
            let a = num(&arms[0]["observations"][i]["metrics"][k])?;
            let b = num(&arms[1]["observations"][i]["metrics"][k])?;
            let c = num(&arms[2]["observations"][i]["metrics"][k])?;
            let d = num(&arms[3]["observations"][i]["metrics"][k])?;
            effects.insert(
                k,
                json!({"vertices":[a,b,c,d],"development":b-a,"freight":c-a,"interaction":d-b-c+a}),
            );
        }
        contrasts.push(json!({"epoch":epoch,"effects":effects}));
    }
    let report = json!({"schema":"q04_sector_path_v1","passed":complete,"prior":source.hash,"initial_rate":initial_rate,
        "reference_cost_s":anchor,"arms":arms,"contrasts":contrasts,"elapsed_s":start.elapsed().as_secs_f64(),"workers":2});
    source.unchanged()?;
    write(&out.join("campaign.json"), &report)?;
    require(
        complete,
        "incomplete sector path; retain failed raw evidence",
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn observed_freight_ledger_rejects_overload_and_overdelivery() {
        let mut d = json!({"run_spec":"kinematic-wave;replica=1;freight=consolidated;capacity_kg=2000;max_stops=20;mm=test",
            "cargo_kg":{"requested":3000.,"delivered":3000.},"vehicles":{"offered":[1,2,0],"completed":[1,2,0]},
            "freight":{"consignments":2,"consignments_delivered":2,"trucks_dispatched":2,"trucks_completed":2,
                "truck_legs_on_road_or_pending":0,"consignment_delivery_delay_s":{"mean":100.},
                "plan":{"policy":"consolidated-depot-tours","cargo_kg":3000.,"consignments":2,"trucks":2,"legs":2,"max_truck_load_kg":2100.}}});
        assert!(freight_observation(&d).is_err());
        d["freight"]["plan"]["max_truck_load_kg"] = json!(1500.);
        assert!(freight_observation(&d).is_ok());
        d["cargo_kg"]["delivered"] = json!(3100.);
        assert!(freight_observation(&d).is_err());
    }
    #[test]
    fn freight_threshold_and_cap() {
        assert_eq!(
            freight_step(1000., 100., 99., 3600., true).unwrap().0,
            11000.
        );
        assert_eq!(
            freight_step(1000., 100., 98.999, 3600., true).unwrap().0,
            1000.
        );
        assert_eq!(
            freight_step(21000., 100., 100., 10., true).unwrap().0,
            21000.
        );
        assert!(freight_step(1000., 0., 0., 0., true).is_err());
    }
}

#[path="land.rs"]
mod land;
pub(super) fn land_run(a:&[String])->R<()> {land::run(a)}
pub(super) fn lexland_run(a:&[String])->R<()> {land::lexland_run(a)}
pub(super) fn pareto_run(a:&[String])->R<()> {land::pareto_run(a)}
pub(super) fn exchange_run(a:&[String])->R<()> {land::exchange_run(a)}

pub(super) fn full_q04_frontier_run(a: &[String]) -> R<()> { land::full_q04_frontier_run(a) }

pub(super) fn full_q04_completion_run(a:&[String])->R<()> { land::full_q04_completion_run(a) }
