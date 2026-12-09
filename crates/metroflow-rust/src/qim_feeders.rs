use super::*;

/// Partition the legal link sequence at actual road nodes. A greedy cut at
/// 600 m can leave a final segment shorter than 400 m.
fn spaced_legs(path: &[usize], net: &Net) -> Option<Vec<Vec<usize>>> {
    let mut previous = vec![None; path.len() + 1];
    previous[0] = Some(0);
    for end in 1..=path.len() {
        let mut length = 0.;
        for start in (0..end).rev() {
            length += net.length[path[start]];
            if length > 600. {
                break;
            }
            if length >= 400. && previous[start].is_some() {
                previous[end] = Some(start);
                break;
            }
        }
    }
    let mut end = path.len();
    let mut legs = Vec::new();
    while end > 0 {
        let start = previous[end]?;
        legs.push(path[start..end].to_vec());
        end = start;
    }
    legs.reverse();
    Some(legs)
}

/// Each new stop must be connected to a served stop by legal 400–600 m bus
/// legs in both directions. Rank candidates by newly covered doors, counting
/// walk times at the same precision as the runtime's door-origin fields.
pub(super) fn extend(
    lines: &mut Vec<Line>,
    doors: &BTreeMap<String, usize>,
    edges: &[(usize, usize, f64)],
    xy: &[[f64; 2]],
    ids: &[&str],
    net: &Net,
    periods: &[(f64, f64, f64)],
) -> CoreResult<Value> {
    // A faster route may use a single link longer than a whole feeder leg.
    // Exclude those links while searching, not just when splitting the path.
    let mut link_names = vec![""; net.length.len()];
    for (&name, &i) in &net.link_ix {
        link_names[i] = name;
    }
    let mut arcs = Vec::new();
    let mut costs = Vec::new();
    for (i, &length) in net.length.iter().enumerate() {
        if length <= 600. {
            arcs.push((
                link_names[i].to_owned(),
                net.tail[i].clone(),
                net.head[i].clone(),
            ));
            costs.push(length);
        }
    }
    let turns = net
        .turns
        .iter()
        .filter(|&&(a, b)| net.length[a] <= 600. && net.length[b] <= 600.)
        .map(|&(a, b)| (link_names[a].to_owned(), link_names[b].to_owned()))
        .collect();
    let mut graph = V1RoutingGraph::new(arcs, costs, Some(turns), 8)?;
    let mut stops: BTreeSet<_> = lines.iter().flat_map(|l| l.stops.iter().copied()).collect();
    let mut uncovered = Vec::new();
    let mut islands = 0;
    for &door in doors.values() {
        let field = walk_field(ids.len(), edges, &[door]);
        let nearest = stops
            .iter()
            .map(|&s| field[s] as f32)
            .fold(f32::INFINITY, f32::min);
        if !nearest.is_finite() {
            islands += 1;
        } else if nearest > ACCESS_WALK_MAX_S as f32 {
            uncovered.push(field);
        }
    }
    let mut added = Vec::new();
    while !uncovered.is_empty() {
        let mut candidates = Vec::new();
        for (node, location) in xy.iter().enumerate() {
            if stops.contains(&node) {
                continue;
            }
            let gain = uncovered
                .iter()
                .filter(|f| f[node] as f32 <= ACCESS_WALK_MAX_S as f32)
                .count();
            if gain == 0 {
                continue;
            }
            for &stop in &stops {
                // Euclidean separation is a lower bound on bus leg length.
                let distance = (location[0] - xy[stop][0]).hypot(location[1] - xy[stop][1]);
                candidates.push((Reverse(gain), distance.to_bits(), node, stop));
            }
        }
        candidates.sort_unstable();
        let mut selected = None;
        for (_, _, node, stop) in candidates {
            let mut paths = Vec::new();
            for (a, b) in [(stop, node), (node, stop)] {
                let (routes, _, _) = graph.search_inner(ids[a], ids[b], 1, 2000).map_err(bad)?;
                let Some(path) = routes.first() else { break };
                let links = net.ids(path)?;
                net.check_leg(&links, ids[a], ids[b])?;
                let Some(legs) = spaced_legs(&links, net) else {
                    break;
                };
                paths.push((a, b, legs));
            }
            if paths.len() == 2 {
                selected = Some(paths);
                break;
            }
        }
        let paths = selected.ok_or_else(|| bad(format!(
            "{} walk-connected doors cannot be served with 400–600 m feeder legs", uncovered.len()
        )))?;
        for (a, b, legs) in paths {
            let mut route_stops = vec![a];
            for leg in &legs {
                let last = *leg.last().unwrap();
                let to = ids
                    .binary_search(&net.head[last].as_str())
                    .map_err(|_| bad("unknown feeder stop"))?;
                added.push(json!({"from":route_stops.last(),"to":to,"length_m":leg.iter().map(|&i|net.length[i]).sum::<f64>()}));
                route_stops.push(to);
                stops.insert(to);
            }
            lines.push(Line {
                id: format!("feeder-{a}-{b}"),
                stops: route_stops,
                legs,
                capacity: 60.,
                dwell: 10.,
                departures: departures(periods),
            });
        }
        uncovered.retain(|f| {
            !stops
                .iter()
                .any(|&s| f[s] as f32 <= ACCESS_WALK_MAX_S as f32)
        });
    }
    Ok(json!({"legs":added,"disconnected_doors":islands}))
}
