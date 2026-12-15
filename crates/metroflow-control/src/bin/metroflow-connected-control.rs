//! Independent positive control, selected before either new run using only
//! nominal paths and release times from the frozen static trip table.
#[path = "common/closure_policy.rs"]
mod closure_policy;
use metroflow_control::{
    file_sha,
    qim_acceptance::{path, reseal, write, Harness},
    qim_plan, read_json, require, Result,
};
use serde_json::{json, Value};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque},
    fs,
    path::Path,
};
type Graph = Vec<Vec<usize>>;
fn reach(g: &Graph, a: usize, removed: [usize; 2]) -> Vec<bool> {
    let mut seen = vec![false; g.len()];
    if removed.contains(&a) {
        return seen;
    }
    let mut q = VecDeque::from([a]);
    seen[a] = true;
    while let Some(x) = q.pop_front() {
        for &y in &g[x] {
            if !seen[y] && !removed.contains(&y) {
                seen[y] = true;
                q.push_back(y);
            }
        }
    }
    seen
}
fn shortest(g: &Graph, cost: &[f64], a: usize) -> (Vec<f64>, Vec<usize>) {
    let mut d = vec![f64::INFINITY; g.len()];
    let mut previous = vec![usize::MAX; g.len()];
    d[a] = cost[a];
    let mut q = BinaryHeap::from([Reverse((cost[a].to_bits(), a))]);
    while let Some(Reverse((w, x))) = q.pop() {
        if w != d[x].to_bits() {
            continue;
        }
        for &y in &g[x] {
            let v = d[x] + cost[y];
            if v < d[y] {
                d[y] = v;
                previous[y] = x;
                q.push(Reverse((v.to_bits(), y)));
            }
        }
    }
    (d, previous)
}
fn center(r: &Value) -> Result<(f64, f64)> {
    let points = r["points"].as_array().ok_or("points")?;
    let a = points.first().ok_or("no start")?;
    let b = points.last().ok_or("no end")?;
    Ok((
        (a[0].as_f64().ok_or("x")? + b[0].as_f64().ok_or("x")?) / 2.,
        (a[1].as_f64().ok_or("y")? + b[1].as_f64().ok_or("y")?) / 2.,
    ))
}
fn select(s: &Value, city: &Value, csv: &str) -> Result<Value> {
    let ids = s["link_ids"].as_array().ok_or("links")?;
    let n = ids.len();
    let map: BTreeMap<_, _> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str().unwrap(), i))
        .collect();
    let mut g = vec![vec![]; n];
    let mut cost = vec![0.; n];
    for t in s["allowed_turns"].as_array().ok_or("turns")? {
        g[map[t[0].as_str().unwrap()]].push(map[t[1].as_str().unwrap()]);
    }
    for t in s["route_costs"].as_array().ok_or("costs")? {
        cost[map[t[0].as_str().unwrap()]] = t[1].as_f64().ok_or("cost")?;
    }
    require(
        cost.iter().all(|&x| x > 0.)
            && s["groups"].as_array().ok_or("groups")?.iter().all(|r| {
                r[4].as_f64().unwrap_or_default() + 1e-9 >= s["classes"][0][12].as_f64().unwrap()
            }),
        "invalid costs or car storage",
    )?;
    let sections = city["roadmap"]["sections"].as_array().ok_or("sections")?;
    let (x, y) = center(
        sections
            .iter()
            .find(|r| r["id"] == "b833-13394")
            .ok_or("bridge")?,
    )?;
    let mut candidates = BTreeMap::new();
    for r in sections {
        let id = r["id"].as_str().ok_or("id")?;
        if r["facility"] != "surface"
            || !(r["hierarchy"] == "arterial" || r["hierarchy"] == "collector")
        {
            continue;
        }
        let (u, v) = center(r)?;
        let dist = (x - u).hypot(y - v);
        if dist > 1500. {
            continue;
        }
        if let (Some(&a), Some(&b)) = (
            map.get(format!("{id}|0").as_str()),
            map.get(format!("{id}|1").as_str()),
        ) {
            candidates.insert(id, ([a, b], dist, r["hierarchy"].clone()));
        }
    }
    let mut sources: BTreeMap<usize, Vec<(usize, f64)>> = BTreeMap::new();
    for l in csv.lines().skip(1).take(28613) {
        let p: Vec<_> = l.split(',').collect();
        let release = p[9].parse::<f64>().map_err(|e| e.to_string())?;
        if !(25200.0..36000.).contains(&release) {
            continue;
        }
        sources
            .entry(p[5].parse().unwrap())
            .or_default()
            .push((p[6].parse().unwrap(), p[15].parse().unwrap()));
    }
    let mut users = vec![vec![]; n];
    let mut checked = 0;
    for (a, dests) in sources {
        let (d, pred) = shortest(&g, &cost, a);
        for (b, expected) in dests {
            require(
                (d[b] - expected).abs() <= 0.000501,
                &format!("nominal path mismatch {a}->{b}: {} vs {expected}", d[b]),
            )?;
            let mut k = b;
            loop {
                users[k].push((a, b));
                if k == a {
                    break;
                }
                k = pred[k];
            }
            checked += 1;
        }
    }
    let mut max = 0;
    let mut eligible = 0;
    let mut winner = json!(null);
    for (&id, &(cells, dist, ref hierarchy)) in &candidates {
        let mut cache = BTreeMap::new();
        let mut feasible = 0;
        let mut total = 0;
        let mut pairs = BTreeSet::new();
        for &(a, b) in users[cells[0]].iter().chain(&users[cells[1]]) {
            total += 1;
            let seen = cache.entry(a).or_insert_with(|| reach(&g, a, cells));
            if seen[b] {
                feasible += 1;
                pairs.insert((a, b));
            }
        }
        if feasible > 0 {
            eligible += 1;
        }
        if feasible > max {
            max = feasible;
            winner = json!({"site":id,"cells":cells,"hierarchy":hierarchy,"center_distance_m":dist,"exposed":total,"feasible":feasible,"feasible_distinct_pairs":pairs.len()});
        }
    }
    require(max > 0, "no control available")?;
    winner["eligible_sections"] = json!(eligible);
    winner["candidate_sections"] = json!(candidates.len());
    winner["checked_peak_cars"] = json!(checked);
    winner["rule"]=json!("Surface arterial/collector, endpoint-chord midpoint within 1500 m of b833-13394 midpoint. Maximize [25200,36000) outward cars whose nominal minimum-cost path uses the site and whose first and last cells remain connected under directed allowed turns with both directions deleted. Tie by ascending site ID. No observed travel times or dynamic outcomes used. Nominal free costs checked to CSV rounding.");
    Ok(winner)
}

fn grid_step_and_ablate(arg: Option<&str>) -> (Option<f64>, Option<&str>) {
    match arg {
        Some(s) if s.starts_with("ufine-") => (
            Some(0.3125),
            s.strip_prefix("ufine-").filter(|r| *r != "standard"),
        ),
        Some(s) if s.starts_with("fine-") => (
            Some(0.625),
            s.strip_prefix("fine-").filter(|r| *r != "standard"),
        ),
        Some(s) => (None, Some(s).filter(|r| *r != "standard")),
        None => (None, None),
    }
}

fn main() -> Result<()> {
    let arg = std::env::args().nth(5);
    let (step_override, ablate) = grid_step_and_ablate(arg.as_deref());
    let a: Vec<_> = std::env::args().skip(1).collect();
    require(
        a.len()==4 || (a.len()==5 && a[4]!="standard"),
        "usage: metroflow-connected-control BINS ORIGINAL_DIR STATIC_CSV NEW_DIR [departure|fast|fast-departure|gain300|gain900|gain1800|fine-standard|fine-fast|fine-gain300|ufine-standard|ufine-fast|ufine-gain300]",
    )?;
    let flags = closure_policy::settings(ablate.unwrap_or("standard"))?.0;
    let src = Path::new(&a[1]);
    let csv = Path::new(&a[2]);
    let out = Path::new(&a[3]);
    let man = src.join("closure0.manifest.sparse.json");
    let mm = src.join("closure0.mm.json");
    let city = src.join("city.json");
    require(
        file_sha(&man)? == "22ce4f7d543307e3cdf06d14699450124a3bdf29cf56ce84b955684b2f78da4a"
            && file_sha(&mm)? == "bf892a12fcfebd00c3e7df30314eb1ce87235b21ebdbcae909d4550d54f0b90f"
            && file_sha(&city)?
                == "7c2f17917573390cd0ef959e90b5a0ee807b92f889a21707095ac22da648bce3"
            && file_sha(csv)? == "f82f994a81dcf38ec20b09c497525e8d8623acfe660e743b1b5a65f31c056d1b",
        "expected frozen inputs",
    )?;
    let mut m = read_json(&man)?;
    let mut s = read_json(&mm)?;
    let mut choice = select(
        &m["static"],
        &read_json(&city)?,
        &fs::read_to_string(csv).map_err(|e| e.to_string())?,
    )?;
    for i in 0..2 {
        m["static"]["windows"][i][0] = choice["cells"][i].clone();
    }
    if let Some(dt) = step_override {
        m["static"]["step_s"] = json!(dt);
    }
    choice["step_s"] = m["static"]["step_s"].clone();
    s["manifest_static_identity"] = json!(reseal(&mut m["static"], "identity")?);
    choice["mm_identity"] = json!(reseal(&mut s, "identity")?);
    fs::create_dir(out).map_err(|e| e.to_string())?;
    let dir = out.canonicalize().map_err(|e| e.to_string())?;
    let m1 = dir.join("closure0.manifest.sparse.json");
    let s1 = dir.join("closure0.mm.json");
    write(&m1, &m)?;
    write(&s1, &s)?;
    let bins = Path::new(&a[0]).canonicalize().map_err(|e| e.to_string())?;
    let h = Harness::with_extra(
        std::env::current_dir().map_err(|e| e.to_string())?,
        bins.clone(),
        &[],
    )?;
    h.unchanged()?;
    choice["bins"] = json!({"metroflow-qim-run":file_sha(&bins.join("metroflow-qim-run"))?});
    choice["bridge_manifest"] = json!(file_sha(&m1)?);
    choice["mm"] = json!(file_sha(&s1)?);
    choice["source_csv"] = json!(file_sha(csv)?);
    choice["policy_variant"] = json!(ablate.unwrap_or("standard"));
    write(&dir.join("inputs.json"), &choice)?;
    eprintln!("{choice}");
    let launch = |name: &str| -> Result<()> {
        let mut law = qim_plan::CANDIDATE_SPEC.to_owned();
        if name == "dynamic" {
            law.push_str(";routing=dynamic");
            law.push_str(flags);
        }
        let env = [
            (
                "METROFLOW_QIM_PHYSICS",
                path(&dir.join(format!("{name}.physics.json")))?,
            ),
            (
                "METROFLOW_QIM_TRIP_TABLE",
                path(&dir.join(format!("{name}.csv")))?,
            ),
            (
                "METROFLOW_QIM_TRIP_CELLS",
                format!("{},{}", choice["cells"][0], choice["cells"][1]),
            ),
        ];
        let args = vec![
            "--threads=1".into(),
            path(&m1)?,
            "86400".into(),
            path(&dir.join(format!("{name}.json")))?,
            "28800,43200,64800,86400".into(),
            format!("{law};mm={}", path(&s1)?),
        ];
        h.launch_recorded(
            "metroflow-qim-run",
            &args,
            &dir.join(name),
            None,
            false,
            &env,
        )?;
        let mut seal = json!({});
        for suffix in ["json", "physics.json", "csv", "execution.json"] {
            seal[suffix] = json!(file_sha(&dir.join(format!("{name}.{suffix}")))?);
        }
        write(&dir.join(format!("{name}.seal.json")), &seal)
    };
    if ablate.is_some() {
        launch("dynamic")?;
        h.unchanged()?;
        require(
            choice["bridge_manifest"] == file_sha(&m1)? && choice["mm"] == file_sha(&s1)?,
            "changed ablation inputs",
        )?;
        return write(&dir.join("failures.json"), &json!([]));
    }
    let (x, y) = rayon::ThreadPoolBuilder::new()
        .num_threads(2)
        .build()
        .map_err(|e| e.to_string())?
        .install(|| rayon::join(|| launch("static"), || launch("dynamic")));
    x?;
    y?;
    h.unchanged()?;
    require(
        choice["bridge_manifest"] == file_sha(&m1)? && choice["mm"] == file_sha(&s1)?,
        "inputs changed",
    )?;
    write(&dir.join("failures.json"), &json!([]))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn endpoint_and_turns() {
        let g = vec![vec![1], vec![2], vec![], vec![2]];
        assert!(!reach(&g, 0, [1, 3])[2]);
        assert!(!reach(&g, 3, [1, 3])[2]);
    }
    #[test]
    fn shortest_and_alternate() {
        let g = vec![vec![1, 2], vec![3], vec![3], vec![], vec![]];
        let (d, p) = shortest(&g, &[1., 3., 2., 1., 9.], 0);
        assert_eq!(d[3], 4.);
        assert_eq!(p[3], 2);
        assert!(reach(&g, 0, [2, 4])[3]);
    }
    #[test]
    fn ufine_and_fine_step_parsing() {
        assert_eq!(grid_step_and_ablate(None), (None, None));
        assert_eq!(grid_step_and_ablate(Some("gain300")), (None, Some("gain300")));
        assert_eq!(grid_step_and_ablate(Some("fine-standard")), (Some(0.625), None));
        assert_eq!(
            grid_step_and_ablate(Some("fine-gain300")),
            (Some(0.625), Some("gain300"))
        );
        assert_eq!(
            grid_step_and_ablate(Some("ufine-standard")),
            (Some(0.3125), None)
        );
        assert_eq!(
            grid_step_and_ablate(Some("ufine-gain300")),
            (Some(0.3125), Some("gain300"))
        );
    }
}
