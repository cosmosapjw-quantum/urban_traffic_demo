//! Existing E7: deterministic legal source-geometry projection of the E3 reference.
//! This is not original OD, original capacity, or pedestrian-support equivalence.
use super::*;
const ID7: &str = "akm4-e7-source-geometry-projection-v0";
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct PairPath {
    h: usize,
    d: usize,
    primary: Vec<usize>,
    alternate: Option<Vec<usize>>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
struct Geometry {
    source_sha256: String,
    source_city: String,
    source_schedule: String,
    original_links: usize,
    original_nodes: usize,
    original_turns: usize,
    scc_links: usize,
    eligible_anchors: usize,
    anchors: Vec<usize>,
    stops: Vec<String>,
    edges: Vec<Edge>,
    routes: Vec<PairPath>,
    closed_edges: Vec<usize>,
    selected_bridge_prefix: Option<String>,
}
fn arr(x: &Value) -> Result<&Vec<Value>> {
    x.as_array().ok_or("source array".into())
}
fn strv(x: &Value) -> Result<&str> {
    x.as_str().ok_or("source string".into())
}
fn known(raw: &[u8]) -> Result<(&'static str, String)> {
    let h = hash_bytes(raw);
    let city = match h.as_str() {
        crate::service_feasibility::SOURCE_SHA => "valley",
        crate::service_feasibility::RIVER_SHA => "river",
        crate::service_feasibility::COASTAL_SHA => "coastal",
        _ => return Err("unregistered E7 source".into()),
    };
    Ok((city, h))
}
fn dfs_finish(start: usize, adj: &[Vec<usize>], seen: &mut [bool], out: &mut Vec<usize>) {
    let mut stack = vec![(start, 0usize)];
    seen[start] = true;
    while let Some((i, j)) = stack.last_mut() {
        if *j == adj[*i].len() {
            let i = *i;
            stack.pop();
            out.push(i);
            continue;
        }
        let v = adj[*i][*j];
        *j += 1;
        if !seen[v] {
            seen[v] = true;
            stack.push((v, 0));
        }
    }
}
fn component(edges: &[Edge], adj: &[Vec<usize>]) -> Vec<bool> {
    let n = edges.len();
    let mut rev = vec![vec![]; n];
    let mut seen = vec![false; n];
    let mut finish = vec![];
    for (i, a) in adj.iter().enumerate() {
        for &j in a {
            rev[j].push(i);
        }
    }
    for i in 0..n {
        if !seen[i] {
            dfs_finish(i, adj, &mut seen, &mut finish);
        }
    }
    seen.fill(false);
    let mut best = vec![];
    let mut tie = String::new();
    for i in finish.into_iter().rev() {
        if seen[i] {
            continue;
        }
        let mut stack = vec![i];
        seen[i] = true;
        let mut c = vec![];
        while let Some(u) = stack.pop() {
            c.push(u);
            for &v in &rev[u] {
                if !seen[v] {
                    seen[v] = true;
                    stack.push(v);
                }
            }
        }
        let k = c.iter().map(|&j| edges[j].id.as_str()).min().unwrap();
        if c.len() > best.len() || (c.len() == best.len() && k < tie.as_str()) {
            tie = k.to_owned();
            best = c;
        }
    }
    let mut keep = vec![false; n];
    for i in best {
        keep[i] = true;
    }
    keep
}
fn shortest(
    edges: &[Edge],
    adj: &[Vec<usize>],
    starts: &[Vec<usize>],
    keep: &[bool],
    o: usize,
    d: usize,
    ban: &BTreeSet<usize>,
) -> Option<Vec<usize>> {
    let n = edges.len();
    let mut pred = vec![usize::MAX; n];
    let mut q = VecDeque::new();
    for &i in &starts[o] {
        if keep[i] && !ban.contains(&i) {
            pred[i] = usize::MAX - 1;
            q.push_back(i);
        }
    }
    while let Some(i) = q.pop_front() {
        if edges[i].to == d {
            let mut p = vec![i];
            let mut a = i;
            while pred[a] != usize::MAX - 1 {
                a = pred[a];
                p.push(a);
            }
            p.reverse();
            return Some(p);
        }
        for &j in &adj[i] {
            if keep[j] && !ban.contains(&j) && pred[j] == usize::MAX {
                pred[j] = i;
                q.push_back(j);
            }
        }
    }
    None
}
fn geometry(raw: &[u8]) -> Result<Geometry> {
    let (city, source_sha256) = known(raw)?;
    let m: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    let s = &m["static"];
    let ids = arr(&s["link_ids"])?;
    let groups = arr(&s["groups"])?;
    let arcs = arr(&s["route_arcs"])?;
    let turn_rows = arr(&s["allowed_turns"])?;
    need(
        ids.len() == groups.len() && ids.len() == arcs.len(),
        "source graph shape",
    )?;
    let mut nodes = BTreeSet::new();
    let mut endpoints = BTreeMap::new();
    for a in arcs {
        let id = strv(&a[0])?;
        let o = strv(&a[1])?;
        let d = strv(&a[2])?;
        nodes.insert(o.to_owned());
        nodes.insert(d.to_owned());
        need(endpoints.insert(id, (o, d)).is_none(), "duplicate arc")?;
    }
    let stops = nodes.into_iter().collect::<Vec<_>>();
    let node_ix = stops
        .iter()
        .enumerate()
        .map(|(i, x)| (x.as_str(), i))
        .collect::<BTreeMap<_, _>>();
    let mut edges = vec![];
    let mut edge_ix = BTreeMap::new();
    for (i, (id, g)) in ids.iter().zip(groups).enumerate() {
        let id = strv(id)?;
        let (o, d) = *endpoints.get(id).ok_or("missing arc endpoint")?;
        let l = g[0].as_f64().ok_or("source length")?;
        need(
            l.is_finite() && l > 0. && l <= 100000.,
            "source length bound",
        )?;
        let lm = (l / 5.).ceil() as u64 * 5;
        need(
            lm > 0 && lm <= 100000 && lm as f64 >= l && (lm as f64 - l) < 5.,
            "aligned length bound",
        )?;
        need(edge_ix.insert(id, i).is_none(), "duplicate edge")?;
        edges.push(Edge {
            id: id.into(),
            from: node_ix[o],
            to: node_ix[d],
            length_m: lm,
            original_length_bits: Some(l.to_bits()),
        });
    }
    let original_nodes = stops.len();
    let original_links = edges.len();
    let original_turns = turn_rows.len();
    let expected = match city {
        "valley" => (1586, 549, 3314),
        "river" => (3158, 992, 7442),
        _ => (2696, 849, 6348),
    };
    need(
        (original_links, original_nodes, original_turns) == expected,
        "source graph census",
    )?;
    let mut adj = vec![vec![]; edges.len()];
    let mut starts = vec![vec![]; stops.len()];
    let mut turns = BTreeSet::new();
    for (i, e) in edges.iter().enumerate() {
        starts[e.from].push(i);
    }
    for t in turn_rows {
        let i = *edge_ix.get(strv(&t[0])?).ok_or("turn from")?;
        let j = *edge_ix.get(strv(&t[1])?).ok_or("turn to")?;
        need(
            edges[i].to == edges[j].from && turns.insert((i, j)),
            "illegal original turn",
        )?;
        adj[i].push(j);
    }
    for xs in adj.iter_mut().chain(starts.iter_mut()) {
        xs.sort_unstable_by(|&i, &j| edges[i].id.cmp(&edges[j].id));
    }
    let keep = component(&edges, &adj);
    let scc_links = keep.iter().filter(|&&x| x).count();
    let mut incoming = vec![false; stops.len()];
    let mut outgoing = vec![false; stops.len()];
    for (i, e) in edges.iter().enumerate() {
        if keep[i] {
            outgoing[e.from] = true;
            incoming[e.to] = true;
        }
    }
    let mut candidates = BTreeSet::new();
    for a in arr(&s["activities"])? {
        let label: Value = serde_json::from_str(strv(&a[0])?).map_err(|e| e.to_string())?;
        if label["kind"] == "residential" {
            if let Some(node) = a[3].as_str() {
                if let Some(&i) = node_ix.get(node) {
                    if incoming[i] && outgoing[i] {
                        candidates.insert(i);
                    }
                }
            }
        }
    }
    let candidates = candidates.into_iter().collect::<Vec<_>>();
    need(
        candidates.len() >= 16,
        "insufficient original residential anchors",
    )?;
    let anchors = (0..16)
        .map(|i| candidates[i * (candidates.len() - 1) / 15])
        .collect::<Vec<_>>();
    let selected_bridge_prefix = edges
        .iter()
        .enumerate()
        .filter(|(i, e)| keep[*i] && e.id.starts_with("b:"))
        .filter_map(|(_, e)| e.id.rsplit_once('|').map(|(p, _)| p.to_owned()))
        .min();
    let ban = edges
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            selected_bridge_prefix
                .as_ref()
                .is_some_and(|p| e.id.rsplit_once('|').is_some_and(|(x, _)| x == p))
        })
        .map(|(i, _)| i)
        .collect::<BTreeSet<_>>();
    let mut routes = vec![];
    let mut used = BTreeSet::new();
    for h in 0..16 {
        for d in 0..16 {
            if h == d {
                continue;
            }
            let primary = shortest(
                &edges,
                &adj,
                &starts,
                &keep,
                anchors[h],
                anchors[d],
                &BTreeSet::new(),
            )
            .ok_or("unreachable anchor")?;
            let alternate = if primary.iter().any(|i| ban.contains(i)) {
                shortest(&edges, &adj, &starts, &keep, anchors[h], anchors[d], &ban)
            } else {
                None
            };
            for p in std::iter::once(&primary).chain(alternate.iter()) {
                need(
                    edges[p[0]].from == anchors[h]
                        && edges[*p.last().unwrap()].to == anchors[d]
                        && p.windows(2).all(|x| turns.contains(&(x[0], x[1])))
                        && p.iter().copied().collect::<BTreeSet<_>>().len() == p.len(),
                    "invalid projected route",
                )?;
                used.extend(p.iter().copied());
            }
            routes.push(PairPath {
                h,
                d,
                primary,
                alternate,
            });
        }
    }
    let mut remap = vec![usize::MAX; edges.len()];
    let mut selected = vec![];
    for i in used {
        remap[i] = selected.len();
        selected.push(edges[i].clone());
    }
    let closed_edges = ban
        .into_iter()
        .filter_map(|i| (remap[i] != usize::MAX).then_some(remap[i]))
        .collect();
    for r in &mut routes {
        for i in &mut r.primary {
            *i = remap[*i];
        }
        if let Some(p) = &mut r.alternate {
            for i in p {
                *i = remap[*i];
            }
        }
    }
    Ok(Geometry {
        source_sha256,
        source_city: strv(&s["city_identity"])?.into(),
        source_schedule: strv(&s["schedule_identity"])?.into(),
        original_links,
        original_nodes,
        original_turns,
        scc_links,
        eligible_anchors: candidates.len(),
        anchors,
        stops,
        edges: selected,
        routes,
        closed_edges,
        selected_bridge_prefix,
    })
}
fn source_freight7(raw: &[u8]) -> Result<Vec<(String, u64)>> {
    known(raw)?;
    let m: Value = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
    let mut xs = vec![];
    let mut ids = BTreeSet::new();
    for r in arr(&m["calendar"]["freight"])? {
        let id = strv(&r[0])?.to_owned();
        let g = r[2].as_f64().ok_or("freight kg")? * 1000.;
        need(
            g.is_finite()
                && g > 0.
                && (g - g.round()).abs() < 1e-8
                && g <= 1000000.
                && ids.insert(id.clone()),
            "source freight identity",
        )?;
        xs.push((id, g.round() as u64));
    }
    need(
        sum(xs.iter().map(|x| x.1))? == 1000000,
        "source freight total",
    )?;
    Ok(xs)
}
fn projected_input(authored: &Plan, g: &Geometry, weekend: bool, day: usize) -> Result<Input> {
    let mut x = authored.road.clone();
    x.name = format!(
        "{ID7}:{}:n{}:weekend{}:day{day}",
        &g.source_sha256[..12],
        authored.residents.len(),
        u8::from(weekend)
    );
    x.stops = g.stops.clone();
    x.edges = g.edges.clone();
    x.incidents.clear();
    for &e in &g.closed_edges {
        for (a, b) in [(8 * 3600, 9 * 3600), (17 * 3600, 18 * 3600)] {
            x.incidents.push(Incident {
                edge: e,
                from: a * HZ,
                until: b * HZ,
            });
        }
    }
    let table = g
        .routes
        .iter()
        .map(|r| ((r.h, r.d), r))
        .collect::<BTreeMap<_, _>>();
    for r in &mut x.trips {
        let p = table.get(&(r.from, r.to)).ok_or("district route")?;
        let alt = (r.vehicle / 16 + r.vehicle) % 2 == 0;
        r.path = if alt {
            p.alternate.as_ref().unwrap_or(&p.primary)
        } else {
            &p.primary
        }
        .clone();
        r.from = g.anchors[r.from];
        r.to = g.anchors[r.to];
    }
    // Original support cannot be inferred from projected authored owner IDs.
    x.original_source_sha256 = Some(g.source_sha256.clone());
    x.original_bus_unassessed_trip_q = if weekend { 25000 * Q } else { 30000 * Q };
    x.original_cargo_unassessed_g = 1000000;
    x.check()?;
    Ok(x)
}
fn run(raw: &[u8], n: usize, weekend: bool) -> Result<Value> {
    let (city, _) = known(raw)?;
    need(
        n == 1000
            || (n == 100000 && ((city == "river" && !weekend) || (city == "coastal" && weekend))),
        "registered E7 arm",
    )?;
    let g = geometry(raw)?;
    let freight = source_freight7(raw)?;
    let base = build_with_freight_day(
        Config {
            population: n,
            step: 4,
            stress: false,
        },
        &freight,
        weekend,
    )?;
    let mut epochs = vec![];
    let mut extra = vec![];
    let geometry_sha = sha(&g)?;
    for day in 0..3 {
        // Retain the authored independent ground path; only road carriers consume projected geometry.
        let p = day_input_calendar(&base, &extra, false, day, weekend)?;
        let x = projected_input(&p, &g, weekend, day)?;
        let (s, executed, skipped, work, _) = run_road(&x, true)?;
        let rows = owner_rows(&p, &s.people)?;
        let m = metrics(&rows)?;
        let bd = boundary(&x, &s, m.completed == m.requested)?;
        let ph = physical(&x, &s)?;
        let new = if bd.quiescent && day < 2 {
            activate(&base.residents, &extra, &m.access, true)?
        } else {
            vec![]
        };
        let mut stock = [0usize; 16];
        for &i in extra.iter().chain(&new) {
            stock[destination(i, base.residents[i].home)] += 1;
        }
        let run_rows = x
            .trips
            .iter()
            .zip(&s.runs)
            .map(|(r, v)| {
                json!([r.class, r.vehicle, r.from, r.to, r.path, r.depart, r.seats_q, r.cargo_g, v])
            })
            .collect::<Vec<_>>();
        let owners = x
            .people
            .iter()
            .zip(&s.people)
            .map(|(o, v)| json!([o, v]))
            .collect::<Vec<_>>();
        let cargo = x
            .cargo
            .iter()
            .zip(&s.cargo)
            .map(|(o, v)| json!([o, v]))
            .collect::<Vec<_>>();
        let rr = json!({"day":day,"absolute_start_tick":x.absolute_start,"observation_tick":x.absolute_start+NOON,"update_tick":x.absolute_start+DAY,
  "input_sha256":ph.input_sha,"physical_sha256":ph.state_sha,"source_od_sha256":sha(&rows.iter().map(|r|(&r.0,&r.1,&r.2,&r.3,&r.4)).collect::<Vec<_>>())?,
  "rows":rows,"metrics":m,"boundary":bd,"extra_before":extra,"activated_after":new,"destination_spare_used":stock,
  "road_totals":ph.road_totals,"road_runs":run_rows,"road_owners":owners,"cargo":cargo,"vehicles":s.vehicles,"queues":s.queues,"pending":s.pending,
  "road_completed_runs":ph.completed_runs,"road_cancelled_runs":ph.cancelled_runs,"road_active_runs":ph.active_runs,
  "cargo_requested_g":ph.requested_cargo_g,"cargo_delivered_g":ph.delivered_cargo_g,"executed_steps":executed,"skipped_steps":skipped,"work":work});
        let proceed = bd.quiescent;
        extra.extend(new);
        epochs.push(rr);
        if !proceed {
            break;
        }
    }
    let done = epochs.len() == 3 && epochs.iter().all(|e| e["boundary"]["quiescent"] == true);
    Ok(
        json!({"schema":ID7,"city":city,"weekend":weekend,"population":n,"geometry_sha256":geometry_sha,"geometry":g,
  "ground_scope":"unchanged authored E3 walking law, no original pedestrian support claim",
  "source_scope":"projected authored residents and freight OD; original full source support separately K13",
  "initial_registry_sha256":sha(&base.residents)?,"epochs":epochs,"status":if done{"COMPLETE_THREE_DAYS"}else{"BLOCKED_AT_DAY_BOUNDARY"},"release_accepted":false}),
    )
}
pub fn command(a: &[String]) -> Result<Value> {
    match a {
        [m, root, threads] if m == "audit" => {
            let threads=threads.parse().map_err(|_| "audit threads")?;
            crate::e7_audit::audit(Path::new(root), threads).map_err(Into::into)
        }
        [m, actual, reference] if m == "audit-compare" => {
            let a:Value=serde_json::from_slice(&fs::read(actual).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            let b:Value=serde_json::from_slice(&fs::read(reference).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            crate::e7_audit::compare(&a,&b).map_err(Into::into)
        }
        [m, p] if m == "geometry" => {
            serde_json::to_value(geometry(&fs::read(p).map_err(|e| e.to_string())?)?)
                .map_err(|e| e.to_string())
        }
        [m, p, n, d] if m == "run" => run(
            &fs::read(p).map_err(|e| e.to_string())?,
            n.parse().map_err(|_| "population")?,
            match d.as_str() {
                "weekday" => false,
                "weekend" => true,
                _ => return Err("day type".into()),
            },
        ),
        _ => Err("usage geometry MANIFEST | run MANIFEST N weekday|weekend | audit ROOT THREADS | audit-compare ACTUAL REFERENCE".into()),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_original_geometry_has_all_district_pairs() -> Result<()> {
        let m=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts/akm3_k11_original_preflight_20261130/manifests/river_weekday_s17.dt10.json");
        let raw = fs::read(m).map_err(|e| e.to_string())?;
        let v = serde_json::to_value(geometry(&raw)?).map_err(|e| e.to_string())?;
        assert_eq!(v["anchors"].as_array().unwrap().len(), 16);
        assert_eq!(v["routes"].as_array().unwrap().len(), 240);
        assert_eq!(v["original_links"], 3158);
        assert!(v["edges"]
            .as_array()
            .unwrap()
            .iter()
            .all(|e| e["original_length_bits"].is_u64()));
        Ok(())
    }
    #[test]
    fn weekend_registry_and_clock() -> Result<()> {
        let p = build_with_freight_day(
            Config {
                population: 1000,
                step: 4,
                stress: false,
            },
            &[("a".into(), 1000000)],
            true,
        )?;
        assert_eq!(
            p.residents
                .iter()
                .filter(|x| x.mode == Mode::Stationary)
                .count(),
            500
        );
        assert_eq!(
            p.residents
                .iter()
                .filter(|x| x.purpose == Purpose::School)
                .count(),
            0
        );
        let d = day_input_calendar(&p, &[500], false, 1, true)?;
        let r = &d.residents[500];
        assert!((10 * 3600 * HZ..12 * 3600 * HZ).contains(&(r.depart.unwrap() + START)));
        assert!((16 * 3600 * HZ..18 * 3600 * HZ).contains(&(r.return_requested.unwrap() + START)));
        Ok(())
    }
}
