//! Geometry-derived incremental shared job/service capacity, fixed support.
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};
const LOCK_LAND: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../artifacts/qim_q04_land_20261203/checkpoint_sources.json"
));
const Q: i64 = 1_000_000;
const BUD: [i64; 2] = [1000, 500];
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Site {
    id: String,
    job: i64,
    service: i64,
    capacity: i64,
    reserve: i64,
    area_m2: f64,
    density: f64,
    cap: [i64; 2],
    score: [i64; 2],
    requested: [u64; 2],
    completed: [u64; 2],
}
fn score(n: u64, k: u64) -> R<i64> {
    require(k <= n, "invalid score count")?;
    Ok(if n == 0 {
        0
    } else {
        ((k as u128) * (Q as u128) / (n as u128)) as i64
    })
}
fn site_census(src: &Source, snap: &Value, e: &Value) -> R<Vec<Site>> {
    purpose_observations(src)?;
    let sm = map(e, "service_opportunities_by_block")?;
    let mut obs = BTreeMap::<String, ([u64; 2], [u64; 2])>::new();
    for row in src.access["full"]["choice_by_purpose_od"]
        .as_array()
        .ok_or("OD rows")?
    {
        let g = match string(&row[2])? {
            "\"work\"" => 0,
            "\"service\"" => 1,
            _ => continue,
        };
        let x = obs.entry(string(&row[1])?.to_owned()).or_default();
        x.0[g] = x.0[g]
            .checked_add(integer(&row[3])?)
            .ok_or("request overflow")?;
        x.1[g] = x.1[g]
            .checked_add(integer(&row[4])?)
            .ok_or("completion overflow")?;
    }
    let doors: BTreeSet<&str> = src.mm["doors"]
        .as_array()
        .ok_or("doors")?
        .iter()
        .map(|x| string(&x[0]))
        .collect::<R<_>>()?;
    let mut result = vec![];
    let mut ids = BTreeSet::new();
    for b in snap["blocks"].as_array().ok_or("blocks")? {
        let id = string(&b["id"])?.to_owned();
        require(ids.insert(id.clone()), "duplicate site")?;
        let density = match string(&b["use"])? {
            "residential" => 15.,
            "mixed" => 250.,
            "commercial" => 450.,
            "industrial" => 140.,
            "open_space" | "buffer" => 0.,
            _ => return Err("unknown zoning".into()),
        };
        let area_m2 = num(&b["area_m2"])?;
        let k = integer(&b["job_capacity"])? as i64;
        let j = integer(&b["jobs"])? as i64;
        require(
            k == (0.65 * area_m2 / 10000. * density).floor() as i64 && j <= k,
            "atlas geometry capacity",
        )?;
        if j == 0 {
            continue;
        }
        require(
            density > 0. && doors.contains(id.as_str()),
            "positive stock door",
        )?;
        let s = sm.get(&id).ok_or("service support")?;
        require(*s > 0. && s.fract() == 0., "integer service proxy")?;
        let reserve = k - j;
        let (n, c) = obs.get(&id).copied().unwrap_or_default();
        let mut cap = [0; 2];
        let mut scores = [0; 2];
        for g in 0..2 {
            if n[g] > 0 {
                cap[g] = reserve.min(100);
            }
            scores[g] = score(n[g], c[g])?;
        }
        result.push(Site {
            id,
            job: j,
            service: *s as i64,
            capacity: k,
            reserve,
            area_m2,
            density,
            cap,
            score: scores,
            requested: n,
            completed: c,
        });
    }
    result.sort_by(|a, b| a.id.cmp(&b.id));
    require(result.len() == sm.len(), "locked stock census")?;
    Ok(result)
}
fn sites(src: &Source, snap: &Value, e: &Value) -> R<Vec<Site>> {
    let v = site_census(src, snap, e)?;
    require(
        v.iter().map(|s| s.job).sum::<i64>() == 45000
            && v.iter().map(|s| s.service).sum::<i64>() == 44000,
        "locked stock census",
    )?;
    Ok(v)
}
const AREA_SCALE: i64 = 31500;
fn area_cost(d: f64) -> R<i64> {
    match d {
        15. => Ok(2100),
        250. => Ok(126),
        450. => Ok(70),
        140. => Ok(225),
        _ => Err("unknown atlas area density".into()),
    }
}
fn area_units(s: &[Site], x: &[[i64; 2]]) -> R<i64> {
    require(s.len() == x.len(), "area dimension")?;
    s.iter().zip(x).try_fold(0i64, |a, (site, b)| {
        a.checked_add(
            area_cost(site.density)?
                .checked_mul(b[0] + b[1])
                .ok_or("area product overflow")?,
        )
        .ok_or("area sum overflow".into())
    })
}
fn cut(s: &[Site], budget: [i64; 2]) -> i64 {
    [
        budget[0] + budget[1],
        budget[1] + s.iter().map(|x| x.reserve.min(x.cap[0])).sum::<i64>(),
        budget[0] + s.iter().map(|x| x.reserve.min(x.cap[1])).sum::<i64>(),
        s.iter().map(|x| x.reserve.min(x.cap[0] + x.cap[1])).sum(),
    ]
    .into_iter()
    .min()
    .unwrap_or(0)
}
fn objective(s: &[Site], x: &[[i64; 2]]) -> (i64, i64, [i64; 2]) {
    let mut t = [0, 0];
    let mut u = 0;
    for (a, b) in s.iter().zip(x) {
        for g in 0..2 {
            t[g] += b[g];
            u += a.score[g] * b[g];
        }
    }
    (t[0] + t[1], u, t)
}
fn feasible(s: &[Site], x: &[[i64; 2]], budget: [i64; 2]) -> R<()> {
    require(s.len() == x.len(), "allocation dimension")?;
    require(
        s.iter().zip(x).all(|(a, b)| {
            b[0] >= 0
                && b[1] >= 0
                && b[0] <= a.cap[0]
                && b[1] <= a.cap[1]
                && b[0] + b[1] <= a.reserve
        }),
        "shared reserve violation",
    )?;
    let (_, _, t) = objective(s, x);
    require(t[0] <= budget[0] && t[1] <= budget[1], "city budget")
}
fn greedy(s: &[Site], order: [usize; 2], budget: [i64; 2], shared: bool) -> Vec<[i64; 2]> {
    let mut x = vec![[0, 0]; s.len()];
    for g in order {
        let mut ix: Vec<_> = (0..s.len()).collect();
        ix.sort_by_key(|&i| (Reverse(s[i].score[g]), &s[i].id));
        let mut left = budget[g];
        for i in ix {
            let cap = if shared {
                s[i].cap[g].min(s[i].reserve - x[i][1 - g])
            } else {
                s[i].cap[g]
            };
            let n = cap.min(left);
            x[i][g] = n;
            left -= n;
            if left == 0 {
                break;
            }
        }
    }
    x
}
#[derive(Clone, Debug)]
struct Edge {
    to: usize,
    rev: usize,
    cap: i64,
    cost: i64,
}
fn edge(g: &mut [Vec<Edge>], u: usize, v: usize, cap: i64, cost: i64) -> usize {
    let i = g[u].len();
    let j = g[v].len();
    g[u].push(Edge {
        to: v,
        rev: j,
        cap,
        cost,
    });
    g[v].push(Edge {
        to: u,
        rev: i,
        cap: 0,
        cost: -cost,
    });
    i
}
fn solve(s: &[Site], budget: [i64; 2]) -> R<(Vec<[i64; 2]>, Value)> {
    solve_mode(s, budget, false)
}
fn solve_mode(s: &[Site], budget: [i64; 2], lex: bool) -> R<(Vec<[i64; 2]>, Value)> {
    require(
        budget.iter().all(|&v| (0..=1500).contains(&v))
            && s.len() <= 10000
            && s.iter().all(|x| {
                x.reserve >= 0
                    && x.reserve <= 1_000_000
                    && x.cap.iter().all(|&v| v >= 0 && v <= 100)
                    && x.score.iter().all(|&v| (0..=Q).contains(&v))
            }),
        "bounded flow domain",
    )?;
    let scale = if lex {
        1 + budget.iter().sum::<i64>() * 2030
    } else {
        1
    };
    let cost_of = |x: &Site, g: usize| -> R<i64> {
        let c = scale
            .checked_mul(Q - x.score[g])
            .ok_or("edge score overflow")?;
        Ok(c.checked_add(if lex { area_cost(x.density)? } else { 0 })
            .ok_or("edge area overflow")?)
    };
    let costs = s
        .iter()
        .map(|x| Ok([cost_of(x, 0)?, cost_of(x, 1)?]))
        .collect::<R<Vec<[i64; 2]>>>()?;
    let (x, mut cert) = solve_costs(s, budget, &costs)?;
    let (m, u, _) = objective(s, &x);
    let area = if lex { area_units(s, &x)? } else { 0 };
    let expect = scale
        .checked_mul(Q * m - u)
        .and_then(|v| v.checked_add(area))
        .ok_or("objective overflow")?;
    require(cert["min_cost"] == expect, "historic cost objective")?;
    if lex {
        cert["score_scale"] = json!(scale);
        cert["area_scale"] = json!(AREA_SCALE);
        cert["area_units"] = json!(area);
    }
    Ok((x, cert))
}
fn solve_costs(s: &[Site], budget: [i64; 2], costs: &[[i64; 2]]) -> R<(Vec<[i64; 2]>, Value)> {
    require(
        budget.iter().all(|&v| (0..=1500).contains(&v))
            && s.len() <= 10000
            && s.iter().all(|x| {
                x.reserve >= 0
                    && x.reserve <= 1_000_000
                    && x.cap.iter().all(|&v| v >= 0 && v <= 100)
                    && x.score.iter().all(|&v| (0..=Q).contains(&v))
            }),
        "bounded flow domain",
    )?;
    require(
        s.len() == costs.len() && costs.iter().flatten().all(|&x| x >= 0),
        "explicit cost domain",
    )?;
    let h = costs.iter().flatten().copied().max().unwrap_or(0) as i128;
    let maxflow = budget.iter().sum::<i64>() as i128;
    require(
        8 * h < (i64::MAX / 4) as i128 && 4 * maxflow * h < i64::MAX as i128,
        "explicit flow arithmetic bound",
    )?;
    let n = s.len() + 4;
    let sink = n - 1;
    let mut g = vec![vec![]; n];
    edge(&mut g, 0, 1, budget[0], 0);
    edge(&mut g, 0, 2, budget[1], 0);
    let mut ix = Vec::with_capacity(s.len());
    for (i, x) in s.iter().enumerate() {
        let v = 3 + i;
        let a = edge(&mut g, 1, v, x.cap[0], costs[i][0]);
        let b = edge(&mut g, 2, v, x.cap[1], costs[i][1]);
        ix.push([a, b]);
        edge(&mut g, v, sink, x.reserve, 0);
    }
    let mut pi = vec![0i64; n];
    let mut flow = 0;
    let mut cost = 0i64;
    let mut iterations = 0;
    const INF: i64 = i64::MAX / 4;
    let mut d = vec![INF; n];
    let mut prev = vec![None; n];
    let mut heap = BinaryHeap::new();
    let mut path = Vec::with_capacity(n);
    loop {
        d.fill(INF);
        prev.fill(None);
        heap.clear();
        path.clear();
        d[0] = 0;
        heap.push(Reverse((0i64, 0usize)));
        while let Some(Reverse((dist, u))) = heap.pop() {
            if dist != d[u] {
                continue;
            }
            for (i, e) in g[u].iter().enumerate() {
                if e.cap == 0 {
                    continue;
                }
                let c = e
                    .cost
                    .checked_add(pi[u])
                    .and_then(|x| x.checked_sub(pi[e.to]))
                    .ok_or("reduced cost overflow")?;
                require(c >= 0, "negative reduced residual cost")?;
                let z = dist.checked_add(c).ok_or("distance overflow")?;
                if z < d[e.to] {
                    d[e.to] = z;
                    prev[e.to] = Some((u, i));
                    heap.push(Reverse((z, e.to)));
                }
            }
        }
        if d[sink] == INF {
            break;
        }
        for i in 0..n {
            pi[i] = pi[i]
                .checked_add(d[i].min(d[sink]))
                .ok_or("potential overflow")?;
        }
        let mut v = sink;
        let mut amount = i64::MAX;
        while v != 0 {
            let (u, i) = prev[v].ok_or("augment path")?;
            amount = amount.min(g[u][i].cap);
            path.push((u, i));
            v = u;
            require(path.len() < n, "cyclic augment path")?;
        }
        require(amount > 0, "zero augment")?;
        for &(u, i) in &path {
            let e = g[u][i].clone();
            g[u][i].cap -= amount;
            g[e.to][e.rev].cap += amount;
            cost = cost
                .checked_add(amount.checked_mul(e.cost).ok_or("cost product overflow")?)
                .ok_or("cost sum overflow")?;
        }
        flow += amount;
        iterations += 1;
        require(flow <= budget.iter().sum::<i64>(), "flow budget")?;
    }
    let x: Vec<[i64; 2]> = s
        .iter()
        .zip(ix)
        .map(|(a, b)| [a.cap[0] - g[1][b[0]].cap, a.cap[1] - g[2][b[1]].cap])
        .collect();
    feasible(s, &x, budget)?;
    let (m, u, _) = objective(s, &x);
    let bound = cut(s, budget);
    let mut minrc = i64::MAX;
    let mut arcs = 0;
    for (u, es) in g.iter().enumerate() {
        for e in es {
            if e.cap > 0 {
                let z = e
                    .cost
                    .checked_add(pi[u])
                    .and_then(|x| x.checked_sub(pi[e.to]))
                    .ok_or("certificate overflow")?;
                minrc = minrc.min(z);
                arcs += 1;
                require(z >= 0, "final reduced cost certificate")?;
            }
        }
    }
    let expect = s
        .iter()
        .zip(&x)
        .zip(costs)
        .try_fold(0i64, |sum, ((_site, v), c)| -> R<i64> {
            let a = v[0].checked_mul(c[0]).ok_or("cost product")?;
            let b = v[1].checked_mul(c[1]).ok_or("cost product")?;
            sum.checked_add(a)
                .and_then(|n| n.checked_add(b))
                .ok_or("cost sum".into())
        })?;
    require(
        m == flow && m == bound && cost == expect,
        "flow certificate",
    )?;
    Ok((
        x,
        json!({"flow":flow,"score":u,"min_cost":cost,"cut":bound,"augmentations":iterations,"residual_arcs":arcs,"min_reduced_cost":if arcs>0{minrc}else{0},"potentials":pi}),
    ))
}

fn allocation_record(s: &[Site], x: &[[i64; 2]], name: &str, certificate: Value) -> R<Value> {
    feasible(s, x, BUD)?;
    let (m, u, t) = objective(s, x);
    let mut rows = vec![];
    let mut area = 0.;
    for (a, b) in s.iter().zip(x) {
        let used = b[0] + b[1];
        let net = used as f64 / a.density;
        require(
            net <= 0.65 * a.area_m2 / 10000. - a.job as f64 / a.density + 1e-9,
            "net area reserve",
        )?;
        area += net;
        rows.push(json!({"block":a.id,"base_job":a.job,"base_service":a.service,"atlas_capacity":a.capacity,"reserve":a.reserve,"job_added":b[0],"service_added":b[1],"remaining":a.reserve-used,"net_ha_equiv":net}));
    }
    Ok(
        json!({"policy":name,"total":m,"score":u,"jobs_added":t[0],"service_added":t[1],"net_ha_equiv":area,"rows":rows,"certificate":certificate}),
    )
}
struct LandCtx<'a> {
    root: &'a Path,
    matrix: &'a Matrix,
    case: &'a Case,
    runner: &'a Runner,
    src: &'a Source,
    snap: &'a Value,
    state: &'a State,
    econ: &'a Value,
    base: &'a Value,
    joint: &'a Value,
    joint_sha: &'a str,
    rate: f64,
    anchor: f64,
    prior_cost: f64,
    origin: Option<(&'a Value, &'a str)>,
}
fn apply_allocation(econ: &Value, snap: &Value, allocation: &Value) -> R<(Stock, Stock)> {
    let mut j = map(econ, "jobs_by_block")?;
    let mut s = map(econ, "service_opportunities_by_block")?;
    require(j.keys().eq(s.keys()), "shared stock support")?;
    let mut capacities = BTreeMap::new();
    for b in snap["blocks"].as_array().ok_or("snapshot blocks")? {
        let id = string(&b["id"])?;
        require(
            capacities
                .insert(id, (integer(&b["jobs"])?, integer(&b["job_capacity"])?))
                .is_none(),
            "duplicate block",
        )?;
    }
    let mut seen = BTreeSet::new();
    let mut t = [0u64; 2];
    for row in allocation["rows"].as_array().ok_or("allocation rows")? {
        let k = string(&row["block"])?;
        require(seen.insert(k), "duplicate reserve row")?;
        let jj = *j.get(k).ok_or("job site")?;
        let ss = *s.get(k).ok_or("service site")?;
        let (old, cap) = *capacities.get(k).ok_or("physical capacity")?;
        let x = integer(&row["job_added"])?;
        let y = integer(&row["service_added"])?;
        let reserve = cap.checked_sub(old).ok_or("job capacity")?;
        require(
            jj == old as f64
                && num(&row["base_job"])? == jj
                && num(&row["base_service"])? == ss
                && integer(&row["atlas_capacity"])? == cap
                && integer(&row["reserve"])? == reserve
                && x <= 100
                && y <= 100
                && x + y <= reserve
                && integer(&row["remaining"])? == reserve - x - y,
            "reserve ledger mismatch",
        )?;
        t[0] += x;
        t[1] += y;
        *j.get_mut(k).ok_or("job site")? += x as f64;
        *s.get_mut(k).ok_or("service site")? += y as f64;
    }
    require(
        seen.len() == j.len()
            && t[0] <= BUD[0] as u64
            && t[1] <= BUD[1] as u64
            && integer(&allocation["jobs_added"])? == t[0]
            && integer(&allocation["service_added"])? == t[1]
            && integer(&allocation["total"])? == t[0] + t[1],
        "reserve ledger totals",
    )?;
    Ok((j, s))
}
fn land_arm(ctx: &LandCtx<'_>, out: &Path, allocation: &Value) -> R<Value> {
    fs::create_dir(out)?;
    write(&out.join("allocation.json"), allocation)?;
    let mut snap = ctx.snap.clone();
    let (j, s) = if let Some((origin, _)) = ctx.origin {
        land_path::consume(ctx.src, ctx.econ, ctx.snap, origin, allocation)?
    } else {
        apply_allocation(ctx.econ, ctx.snap, allocation)?
    };
    for b in snap["blocks"].as_array_mut().ok_or("blocks")? {
        if let Some(v) = j.get(string(&b["id"])?) {
            b["jobs"] = json!(*v as u64);
        }
    }
    seal(&mut snap, "identity")?;
    let h = map(ctx.econ, "freight_attraction_index_by_block")?;
    let f = num(&ctx.econ["freight_declared_kg"])?;
    let (fresh, prep) =
        prepare_snapshot(snap.clone(), ctx.case, ctx.matrix, 5.).map_err(|e| e.to_string())?;
    let (mut m, report) = lift(ctx.joint, &fresh, &j, &s, &h, f, ctx.rate)?;
    let mut state = ctx.state.clone();
    state.epoch = ctx.state.epoch.checked_add(1).ok_or("epoch overflow")?;
    state.time_s += 604800.;
    state.config.increment = 0;
    state.last_projects.clear();
    state.city_identity = string(&snap["identity"])?.to_owned();
    state.services.push("arterial-high".into());
    let mut economic = json!({"schema":"q04_land_economic_v1","identity":"","epoch":state.epoch,"policy":allocation["policy"],
        "physical_job_snapshot":snap["identity"],"population":106000,"jobs_by_block":j,"service_opportunities_by_block":s,
        "freight_attraction_index_by_block":h,"freight_declared_kg_by_block":report["cargo_by_block"],
        "job_stock":sum(&j),"service_stock":sum(&s),"freight_index":sum(&h),"freight_declared_kg":f,
        "parent_economic_identity":ctx.econ["identity"],"prior":ctx.src.hash,"reserve_sha256":file_sha(&out.join("allocation.json"))?,
        "scope":"incremental equal footprint on unused atlas job capacity; base service proxy grandfathered"});
    if let Some((_, h)) = ctx.origin {
        economic["schema"] = json!("q04_lexland_economic_v1");
        economic["reserve_origin_sha256"] = json!(h);
    }
    seal(&mut economic, "identity")?;
    write(&out.join("economic.json"), &economic)?;
    let mut growth = json!({"status":"APPLIED","growth_model":"q04_land_incremental_v1","epoch":state.epoch,"city_identity":ctx.state.city_identity,
        "next_city_identity":state.city_identity,"decided_at_s":state.time_s,"observed_day":[ctx.state.time_s,ctx.state.time_s+86400.],
        "population_after":106000,"increment":0,"pending":state.pending,"economic_identity":economic["identity"],
        "prior":ctx.src.hash,"allocation_sha256":economic["reserve_sha256"],"preparation":prep});
    if let Some((_, h)) = ctx.origin {
        growth["growth_model"] = json!("q04_lexland_path_v1");
        growth["reserve_origin_sha256"] = json!(h);
    }
    state.chain.push(growth.clone());
    write(&out.join("growth.json"), &growth)?;
    let mut mm = prepare_lineage(
        ctx.root,
        ctx.matrix,
        ctx.case,
        &fresh,
        Service::parse("arterial-high").map_err(|e| e.to_string())?,
        false,
        Some((&json!({"chain":state.chain}), ctx.base)),
    )
    .map_err(|e| e.to_string())?;
    same_supply(&ctx.src.mm, &mm)?;
    mm["q04_land_choice"] = json!({"schema":"q04_land_choice_v1","prior":ctx.src.hash,"economic_identity":economic["identity"],
        "economic_sha256":file_sha(&out.join("economic.json"))?,"reserve_sha256":economic["reserve_sha256"],"joint_manifest_sha256":ctx.joint_sha,
        "reference_cost_s":ctx.anchor,"prior_cost_s":ctx.prior_cost,"transfer":report});
    if let Some((_, h)) = ctx.origin {
        mm["q04_land_choice"]["reserve_origin_sha256"] = json!(h);
    }
    reseal(&mut m, &mut mm)?;
    identity(&m, &mm)?;
    let prop = out.join("proposal");
    fs::create_dir(&prop)?;
    write(&prop.join("manifest.json"), &m)?;
    write(&prop.join("mm.json"), &mm)?;
    let bal = out.join("balanced");
    ctx.runner.launch(
        BALANCE,
        &[
            "balance".into(),
            path(&prop.join("manifest.json"))?,
            path(&prop.join("mm.json"))?,
            path(&bal)?,
        ],
        &out.join("balance"),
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
            && bmm["q04_land_choice"] == mm["q04_land_choice"]
            && tol == 1e-10 * num(&report["work"])?
            && (num(&pol["minimum_moved_persons"])? - t).abs() <= tol
            && (num(&pol["measured_l1_persons"])? - 2. * t).abs() <= tol
            && transfer::excess(&bm)? <= tol,
        "work capacity certificate",
    )?;
    let exec = ctx.runner.day(
        &bal.join("manifest.json"),
        &bal.join("mm.json"),
        &out.join("day"),
        86400,
        true,
    )?;
    let observed = Source::read(out, ctx.runner, &ctx.case.id)?;
    economic_binding(&economic, &observed, &snap)?;
    require(
        observed.mm["q04_land_choice"]["economic_sha256"] == file_sha(&out.join("economic.json"))?
            && observed.mm["q04_land_choice"]["reserve_sha256"]
                == file_sha(&out.join("allocation.json"))?
            && spec_without_mm(string(&observed.day["run_spec"])?) == ctx.state.run_spec,
        "land receipt",
    )?;
    observed.bind_state(&mut state)?;
    require(
        serde_json::to_value(&state.stocks)? == serde_json::to_value(&ctx.state.stocks)?,
        "fixed housing",
    )?;
    write(&out.join("snapshot.json"), &snap)?;
    write(&out.join("state.json"), &serde_json::to_value(&state)?)?;
    let mut rec = json!({"passed":true,"policy":allocation["policy"],"prior":ctx.src.hash,"next":observed.hash,
        "allocation_sha256":economic["reserve_sha256"],"economic_sha256":file_sha(&out.join("economic.json"))?,
        "metrics":full_metrics(&observed)?,"purpose_observations":purpose_observations(&observed)?,
        "report":report,"capacity":pol,"execution":exec});
    if let Some((_, h)) = ctx.origin {
        require(
            observed.mm["q04_land_choice"]["reserve_origin_sha256"] == h,
            "origin output binding",
        )?;
        rec["epoch"] = json!(state.epoch);
        rec["rate_after"] = json!(ctx.rate);
        rec["reference_cost_s"] = json!(ctx.anchor);
        rec["reserve_origin_sha256"] = json!(h);
    }
    write(&out.join("receipt.json"), &rec)?;
    Ok(rec)
}
pub(super) fn run(a: &[String]) -> R<()> {
    let [root, matrix_p, cp, bins, out] = a else {
        return Err("adaptive-land ROOT MATRIX CHECKPOINT BIN_DIR NEW_DIR".into());
    };
    let root = Path::new(root).canonicalize()?;
    let cp = Path::new(cp).canonicalize()?;
    require(
        file_sha(Path::new(matrix_p))?
            == "1eb90b60d260feff915b785ed4d425dde0bcc1601ad3ad8200640c73d765655a",
        "matrix identity",
    )?;
    let lock: Value = serde_json::from_str(LOCK_LAND)?;
    for (k, v) in lock["files"].as_object().ok_or("checkpoint files")? {
        require(
            file_sha(&cp.join(k))? == string(v)?,
            &format!("checkpoint hash {k}"),
        )?;
    }
    let runner = Runner::new(Path::new(bins))?;
    for (k, v) in &runner.hashes {
        require(v == string(&lock["bins"][k])?, "helper hash")?;
    }
    let (matrix, _) = Matrix::load(Path::new(matrix_p))?;
    let case = matrix
        .cases
        .iter()
        .find(|c| c.id == "valley_weekday_s7")
        .ok_or("Valley")?;
    let src = Source::read(&cp, &runner, &case.id)?;
    let snap = read(&cp.join("snapshot.json"))?;
    let econ = read(&cp.join("economic.json"))?;
    let state: State = serde_json::from_value(read(&cp.join("state.json"))?)?;
    let rec = read(&cp.join("receipt.json"))?;
    let camp = read(&cp.join("campaign.json"))?;
    let orig = read(&root.join("artifacts/qim_q04_dynamic_20261203/campaign.json"))?;
    let parity = read(&cp.join("reviewed_parity.json"))?;
    require(
        camp["passed"] == true
            && camp["arms"][3]["history"][1] == rec
            && rec["next"] == src.hash
            && camp["contrasts"] == orig["contrasts"]
            && parity
                == read(&root.join("artifacts/qim_q04_dynamic_20261203/reviewed_parity.json"))?
            && parity["passed"] == true
            && state.epoch == 11
            && state.mm_identity == string(&src.mm["identity"])?
            && state.city_identity == string(&snap["identity"])?
            && state.pending == 0
            && econ["epoch"] == 11
            && num(&econ["freight_declared_kg"])? == 21000.
            && src.mm["q04_dynamic_choice"]["economic_sha256"]
                == file_sha(&cp.join("economic.json"))?,
        "prior state identity",
    )?;
    economic_binding(&econ, &src, &snap)?;
    let sites = sites(&src, &snap, &econ)?;
    let independent = greedy(&sites, [0, 1], BUD, false);
    let excess = sites
        .iter()
        .zip(&independent)
        .map(|(s, x)| (x[0] + x[1] - s.reserve).max(0))
        .sum::<i64>();
    let (optimal, cert) = solve(&sites, BUD)?;
    let allocs = [
        allocation_record(&sites, &vec![[0, 0]; sites.len()], "freeze", Value::Null)?,
        allocation_record(
            &sites,
            &greedy(&sites, [0, 1], BUD, true),
            "job_first",
            Value::Null,
        )?,
        allocation_record(
            &sites,
            &greedy(&sites, [1, 0], BUD, true),
            "service_first",
            Value::Null,
        )?,
        allocation_record(&sites, &optimal, "optimal", cert)?,
    ];
    for a in &allocs[..3] {
        require(
            (num(&a["total"])? as i64, num(&a["score"])? as i64)
                <= (
                    num(&allocs[3]["total"])? as i64,
                    num(&allocs[3]["score"])? as i64,
                ),
            "optimizer dominates priority",
        )?;
    }
    let out = Path::new(out);
    fs::create_dir(out)?;
    let out = out.canonicalize()?;
    let start = Instant::now();
    write(&out.join("sites.json"), &json!(sites))?;
    write(
        &out.join("allocation_candidates.json"),
        &json!({"independent_excess":excess,"independent":independent,"allocations":allocs,"budget":BUD}),
    )?;
    let joint = out.join("joint");
    runner.launch(
        UPDATE,
        &[
            "joint".into(),
            path(&cp.join("balanced/manifest.json"))?,
            path(&cp.join("balanced/mm.json"))?,
            path(&cp.join("day/access_0.json"))?,
            path(&cp.join("day/day.json"))?,
            "7200".into(),
            path(&joint)?,
        ],
        &out.join("joint"),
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
        "joint lineage",
    )?;
    let base = read(&cp.join("baseline_manifest.json"))?;
    let anchor = num(&rec["reference_cost_s"])?;
    let prior_cost = transfer::service_cost(&src.access)?.ok_or("service cost")?;
    let rate = transfer::rate(num(&rec["rate_after"])?, 0.15, Some(prior_cost), anchor);
    let js = file_sha(&joint.join("manifest.json"))?;
    let ctx = LandCtx {
        root: &root,
        matrix: &matrix,
        case,
        runner: &runner,
        src: &src,
        snap: &snap,
        state: &state,
        econ: &econ,
        base: &base,
        joint: &jm,
        joint_sha: &js,
        rate,
        anchor,
        prior_cost,
        origin: None,
    };
    let mut arms = vec![];
    for lo in [0usize, 2] {
        let pair = std::thread::scope(|scope| {
            let mut handles = vec![];
            for a in &allocs[lo..lo + 2] {
                let c = &ctx;
                let p = out.join(a["policy"].as_str().unwrap());
                handles.push(scope.spawn(move || land_arm(c, &p, a).map_err(|e| e.to_string())));
            }
            handles.into_iter().map(|x| x.join()).collect::<Vec<_>>()
        });
        for (i, x) in pair.into_iter().enumerate() {
            let a = x.map_err(|_| "worker panic")?.unwrap_or_else(
                |e| json!({"passed":false,"policy":allocs[lo+i]["policy"],"error":e}),
            );
            println!(
                "{}",
                json!({"policy":a["policy"],"passed":a["passed"],"metrics":a["metrics"],"error":a["error"]})
            );
            arms.push(a);
        }
    }
    let pass = arms.iter().all(|a| a["passed"] == true);
    src.unchanged()?;
    write(
        &out.join("campaign.json"),
        &json!({"schema":"q04_land_v1","passed":pass,"prior":src.hash,"independent_excess":excess,
        "allocations":allocs,"arms":arms,"rate_after":rate,"elapsed_s":start.elapsed().as_secs_f64()}),
    )?;
    require(pass, "land campaign incomplete; retain evidence")
}
// Exact area priority and persistent shared reserve.
fn solve_lex(s: &[Site], budget: [i64; 2]) -> R<(Vec<[i64; 2]>, Value)> {
    solve_mode(s, budget, true)
}
fn persistent_remaining(k: i64, j: i64, s: i64, s0: i64) -> R<i64> {
    require(
        k >= j && j >= 0 && s >= s0 && s0 >= 0,
        "persistent stock domain",
    )?;
    let r = (k - j).checked_sub(s - s0).ok_or("reserve overflow")?;
    require(r >= 0, "persistent shared reserve exceeded")?;
    Ok(r)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn site(id: &str, a: i64, b: i64, r: i64, sj: i64, ss: i64) -> Site {
        Site {
            id: id.into(),
            job: 1,
            service: 1,
            capacity: r + 1,
            reserve: r,
            area_m2: 1.,
            density: 1.,
            cap: [a, b],
            score: [sj, ss],
            requested: [1, 1],
            completed: [1, 1],
        }
    }
    #[test]
    fn historical_score_only_actual_certificate_unchanged() {
        let sites: Vec<Site> = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../artifacts/qim_q04_land_20261203/sites.json"
        )))
        .unwrap();
        let prior: Value = serde_json::from_str(include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../artifacts/qim_q04_land_20261203/campaign.json"
        )))
        .unwrap();
        let (x, c) = solve(&sites, BUD).unwrap();
        assert_eq!(
            allocation_record(&sites, &x, "optimal", c).unwrap(),
            prior["allocations"][3]
        );
    }
    #[test]
    fn lex_area_tie_and_persistent_reserve() {
        let mut a = site("a", 1, 1, 1, Q, Q);
        a.density = 15.;
        let mut b = site("b", 1, 1, 1, Q, Q);
        b.density = 450.;
        let (x, _) = solve_lex(&[a, b], [1, 0]).unwrap();
        assert_eq!(x, vec![[0, 0], [1, 0]], "area must break a score tie");
        assert_eq!(
            persistent_remaining(2, 1, 2, 1).unwrap(),
            0,
            "past service must consume reserve"
        );
        assert!(persistent_remaining(2, 1, 3, 1).is_err());
    }
    #[test]
    fn consume_reserve_ledger_rejects_false_remaining_and_duplicates() {
        let econ = json!({"jobs_by_block":{"a":10},"service_opportunities_by_block":{"a":20}});
        let snap = json!({"blocks":[{"id":"a","jobs":10,"job_capacity":12}]});
        let mut a = json!({"rows":[{"block":"a","base_job":10,"base_service":20,"atlas_capacity":12,"reserve":2,
            "job_added":1,"service_added":1,"remaining":1}],"jobs_added":1,"service_added":1,"total":2});
        assert!(apply_allocation(&econ, &snap, &a).is_err());
        a["rows"][0]["remaining"] = json!(0);
        let (j, s) = apply_allocation(&econ, &snap, &a).unwrap();
        assert_eq!(j["a"], 11.);
        assert_eq!(s["a"], 21.);
        let v = a["rows"][0].clone();
        a["rows"].as_array_mut().unwrap().push(v);
        assert!(apply_allocation(&econ, &snap, &a).is_err());
    }
    #[test]
    fn augmenting_path_repairs_greedy() {
        let s = [site("a", 1, 1, 1, Q, Q), site("b", 1, 0, 1, Q - 1, 0)];
        assert_eq!(objective(&s, &greedy(&s, [0, 1], [1, 1], true)).0, 1);
        let (x, c) = solve(&s, [1, 1]).unwrap();
        assert_eq!(x, vec![[0, 1], [1, 0]]);
        assert_eq!(c["flow"], 2);
    }
    #[test]
    fn exhaustive_small_objective() {
        for r0 in 0..=2 {
            for r1 in 0..=2 {
                for a in 0..=2 {
                    for b in 0..=2 {
                        for c in 0..=2 {
                            for d in 0..=2 {
                                let s = [
                                    site("a", a, b, r0, 700000, 1000000),
                                    site("b", c, d, r1, 900000, 200000),
                                ];
                                for j in 0..=2 {
                                    for k in 0..=2 {
                                        let (x, _) = solve(&s, [j, k]).unwrap();
                                        let (m, u, _) = objective(&s, &x);
                                        let mut best = (0, 0);
                                        for x0 in 0..=a {
                                            for y0 in 0..=b {
                                                for x1 in 0..=c {
                                                    for y1 in 0..=d {
                                                        let v = [[x0, y0], [x1, y1]];
                                                        if feasible(&s, &v, [j, k]).is_ok() {
                                                            let (m, u, _) = objective(&s, &v);
                                                            best = best.max((m, u));
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                        assert_eq!((m, u), best);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[path = "land_path.rs"]
mod land_path;
pub(super) fn lexland_run(a: &[String]) -> R<()> {
    land_path::run(a)
}
pub(super) fn pareto_run(a: &[String]) -> R<()> {
    land_path::pareto_run(a)
}
pub(super) fn exchange_run(a: &[String]) -> R<()> {
    land_path::exchange_run(a)
}

pub(super) fn full_q04_frontier_run(a: &[String]) -> R<()> { land_path::full_q04_frontier_run(a) }

pub(super) fn full_q04_completion_run(a:&[String])->R<()> { land_path::full_q04_completion_run(a) }
