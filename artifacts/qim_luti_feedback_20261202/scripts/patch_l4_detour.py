#!/usr/bin/env python3
"""L4 patch: stop-to-stop bus detours around announced closures (prepare option bus_detour)."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

P = "qim_mm_prepare.rs"
sub(P, '''pub fn prepare(root: &Path, matrix: &Matrix, case: &Case, manifest: &Value, service: Service, bridge_urban: bool) -> CoreResult<Value> {
    prepare_lineage(root, matrix, case, manifest, service, bridge_urban, None)
}''', '''pub fn prepare(root: &Path, matrix: &Matrix, case: &Case, manifest: &Value, service: Service, bridge_urban: bool) -> CoreResult<Value> {
    prepare_lineage(root, matrix, case, manifest, service, bridge_urban, None)
}

/// `prepare_lineage` with stop-to-stop bus detours around the manifest's announced closures.
pub fn prepare_lineage_detour(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
) -> CoreResult<Value> {
    prepare_inner(root, matrix, case, manifest, service, bridge_urban, lineage, true)
}''')
sub(P, '''pub fn prepare_lineage(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
) -> CoreResult<Value> {''', '''pub fn prepare_lineage(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
) -> CoreResult<Value> {
    prepare_inner(root, matrix, case, manifest, service, bridge_urban, lineage, false)
}

#[allow(clippy::too_many_arguments)]
fn prepare_inner(
    root: &Path,
    matrix: &Matrix,
    case: &Case,
    manifest: &Value,
    service: Service,
    bridge_urban: bool,
    lineage: Option<(&Value, &Value)>,
    detour: bool,
) -> CoreResult<Value> {''')
sub(P, '''    let mut lines_json = Vec::new();
    let mut stop_nodes = BTreeSet::new();
    let (mut runs, mut bus_km) = (0usize, 0f64);
    for l in &lines {''', '''    // Announced closures (static windows with factor 0) and, with `detour`, a stop-to-stop detour
    // for every bus leg through a closed cell: the shortest legal road path between the same two
    // stops avoiding every closed cell. Stops, their order, the runs and their vehicles stay; a leg
    // without such a path keeps its route (an exact service interruption while it is closed).
    let mut closures: Vec<(usize, f64, f64)> = Vec::new();
    let mut detours: Vec<Vec<(usize, Vec<usize>)>> = vec![Vec::new(); lines.len()];
    let mut interrupted: Vec<Vec<usize>> = vec![Vec::new(); lines.len()];
    if detour {
        let wins: Vec<(f64, f64, f64, f64)> = serde_json::from_value(st["windows"].clone()).map_err(je)?;
        for w in &wins {
            if w.3 == 0. {
                closures.push((w.0 as usize, w.1, w.2));
            }
        }
        let closed: HashSet<usize> = closures.iter().map(|c| c.0).collect();
        if !closed.is_empty() {
            let keep: Vec<usize> = (0..arcs.len()).filter(|&i| net.link_ix.get(arcs[i].0.as_str()).map_or(false, |c| !closed.contains(c))).collect();
            let arcs_d: Vec<(String, String, String)> = keep.iter().map(|&i| arcs[i].clone()).collect();
            let costs_d: Vec<f64> = keep.iter().map(|&i| cost_map.get(arcs[i].0.as_str()).copied().unwrap_or(f64::INFINITY)).collect();
            let open = |x: &str| net.link_ix.get(x).map_or(false, |c| !closed.contains(c));
            let turns_d: Vec<(String, String)> = turns_s.iter().filter(|(a, b)| open(a) && open(b)).cloned().collect();
            let mut gd = V1RoutingGraph::new(arcs_d, costs_d, Some(turns_d), 8)?;
            for (li, l) in lines.iter().enumerate() {
                for (k, leg) in l.legs.iter().enumerate() {
                    if !leg.iter().any(|c| closed.contains(c)) {
                        continue;
                    }
                    let (a, b) = (ids[l.stops[k]], ids[l.stops[k + 1]]);
                    let found = gd.search_inner(a, b, 1, 4000).map_err(bad)?.0.into_iter().find(|p| !p.is_empty());
                    match found.map(|p| net.ids(&p)).transpose()? {
                        Some(cells) if net.check_leg(&cells, a, b).is_ok() && !cells.iter().any(|c| closed.contains(c)) => detours[li].push((k, cells)),
                        _ => interrupted[li].push(k),
                    }
                }
            }
        }
    }
    let mut lines_json = Vec::new();
    let mut stop_nodes = BTreeSet::new();
    let (mut runs, mut bus_km) = (0usize, 0f64);
    for (li, l) in lines.iter().enumerate() {''')
sub(P, '''        lines_json.push(json!({"id": l.id, "stops": l.stops, "legs": l.legs, "sched_s": sched, "departures": l.departures,
            "capacity": l.capacity, "dwell_base_s": l.dwell, "board_s": BOARD_S, "alight_s": ALIGHT_S}));''', '''        let mut lj = json!({"id": l.id, "stops": l.stops, "legs": l.legs, "sched_s": sched, "departures": l.departures,
            "capacity": l.capacity, "dwell_base_s": l.dwell, "board_s": BOARD_S, "alight_s": ALIGHT_S});
        if detour {
            lj["detours"] = json!(detours[li]);
            lj["interrupted_legs"] = json!(interrupted[li]);
        }
        lines_json.push(lj);''')
sub(P, '''    if !lineage_json.is_null() {
        out["lineage"] = lineage_json;
    }
    let id = frozen_city::hash(&serde_json::to_vec(&out).map_err(je)?);''', '''    if !lineage_json.is_null() {
        out["lineage"] = lineage_json;
    }
    if detour {
        out["closures"] = json!(closures);
        out["bus_detour"] = json!({"rule": "announced closures (static windows, factor 0): a bus leaves a stop by the detour of its next leg when the leg's original route would be closed at departure (departure within [start - scheduled leg time, end) of a closed cell of the leg); same stops, order, runs and vehicles; the published timetable is unchanged; a leg without a legal detour keeps its route (exact interruption)",
            "detoured_legs": detours.iter().map(|d| d.len()).sum::<usize>(), "interrupted_legs": interrupted.iter().map(|d| d.len()).sum::<usize>()});
    }
    let id = frozen_city::hash(&serde_json::to_vec(&out).map_err(je)?);''')

M = "v1_qim_mm.rs"
sub(M, '''    dwell_base_s: f64,
    board_s: f64,
    alight_s: f64,
}
#[derive(Deserialize)]
struct ServiceIn {''', '''    dwell_base_s: f64,
    board_s: f64,
    alight_s: f64,
    /// Detour legs (bus_detour inputs): (leg index, road cells between the same stops).
    #[serde(default)]
    detours: Vec<(usize, Vec<usize>)>,
}
#[derive(Deserialize)]
struct ServiceIn {''')
sub(M, '''    doors: Vec<(String, u32)>,
    service: ServiceIn,
}
''', '''    doors: Vec<(String, u32)>,
    service: ServiceIn,
    /// Announced closures (cell, start, end) of bus_detour inputs.
    #[serde(default)]
    closures: Vec<(usize, f64, f64)>,
}
''')
sub(M, '''    alight: f64,
    runs: Vec<u32>,
}
#[derive(Clone, Copy, Debug)]
struct Conn {''', '''    alight: f64,
    runs: Vec<u32>,
    /// Per leg: detour route tag, and the departure intervals in which the original route is
    /// closed (from the announced closures); empty without bus_detour.
    detour: Vec<Option<u32>>,
    closed: Vec<Vec<(f64, f64)>>,
}
#[derive(Clone, Copy, Debug)]
struct Conn {''')
sub(M, '''            let dep: Vec<f64> = (0..n).map(|k| l.sched_s[k] + if k > 0 && k + 1 < n { l.dwell_base_s } else { 0. }).collect();
            if (0..n - 1).any(|k| l.sched_s[k + 1] < dep[k] - 1e-9) {
                return Err(bad(format!("multimodal input: line {} arrives at a stop before it leaves the previous one", l.id)));
            }''', '''            let dep: Vec<f64> = (0..n).map(|k| l.sched_s[k] + if k > 0 && k + 1 < n { l.dwell_base_s } else { 0. }).collect();
            if (0..n - 1).any(|k| l.sched_s[k + 1] < dep[k] - 1e-9) {
                return Err(bad(format!("multimodal input: line {} arrives at a stop before it leaves the previous one", l.id)));
            }
            // Detours: legal legs between the same stops (the bus leaves the road at every stop, so
            // no turn joins a detour to the neighbouring legs), used while the original is closed.
            let mut detour = vec![None; n - 1];
            let mut closed = vec![Vec::new(); n - 1];
            for (k, leg) in &l.detours {
                let k = *k;
                if k + 1 >= n || leg.is_empty() || leg.iter().any(|&c| c >= cells) || tail[leg[0]] != l.stops[k] || head[*leg.last().unwrap()] != l.stops[k + 1]
                    || leg.windows(2).any(|w| !turns.contains(&(w[0], w[1]))) || detour[k].is_some()
                {
                    return Err(bad(format!("multimodal input: detour of leg {k} of line {}", l.id)));
                }
                let tag = match ext_index.get(leg) {
                    Some(&t) => t,
                    None => {
                        ext.push((leg.clone(), bus_class));
                        let t = base + ext.len() as u32 - 1;
                        ext_index.insert(leg.clone(), t);
                        t
                    }
                };
                detour[k] = Some(tag);
                let span = l.sched_s[k + 1] - dep[k];
                for &(c, a, b) in &inp.closures {
                    if l.legs[k].contains(&c) {
                        closed[k].push((a - span, b));
                    }
                }
            }''')
sub(M, '''                alight: l.alight_s,
                runs,
            });''', '''                alight: l.alight_s,
                runs,
                detour,
                closed,
            });''')
sub(M, '''        let tag = mm.net.lines[li].tags[pos as usize];''', '''        let line = &mm.net.lines[li];
        let tag = match line.detour[pos as usize] {
            Some(d) if line.closed[pos as usize].iter().any(|&(a, b)| te >= a && te < b) => d,
            _ => line.tags[pos as usize],
        };''')
# report: detour legs offered
sub(M, '''        serde_json::json!({
            "identity": MM_ID, "input_identity": mm.net.identity,''', '''        let detour_tags: HashSet<u32> = mm.net.lines.iter().flat_map(|l| l.detour.iter().flatten().copied()).collect();
        let detour_legs = self.vtrips.iter().filter(|v| v.mode == 2 && detour_tags.contains(&v.tag)).count();
        serde_json::json!({
            "bus_legs_on_detour": detour_legs, "detour_legs_available": detour_tags.len(),
            "identity": MM_ID, "input_identity": mm.net.identity,''')
print("patched l4")

B = "bin/metroflow-qim-mm-prepare.rs"
sub(B, '''use _metroflow_rust::qim_mm_prepare::{prepare_lineage, Service};''', '''use _metroflow_rust::qim_mm_prepare::{prepare_lineage, prepare_lineage_detour, Service};''')
sub(B, '''    let mut bridge_urban = false;''', '''    let mut bridge_urban = false;
    let mut detour = false;''')
sub(B, '''        if o == "bridge_urban" {
            bridge_urban = true;
        }''', '''        if o == "bridge_urban" {
            bridge_urban = true;
        } else if o == "bus_detour" {
            detour = true;
        }''')
sub(B, '''    let out = prepare_lineage(Path::new(&a[1]), &matrix, case, &manifest, service, bridge_urban, lineage.as_ref().map(|(g, b)| (g, b)))
        .map_err(|e| e.to_string())?;''', '''    let prep = if detour { prepare_lineage_detour } else { prepare_lineage };
    let out = prep(Path::new(&a[1]), &matrix, case, &manifest, service, bridge_urban, lineage.as_ref().map(|(g, b)| (g, b)))
        .map_err(|e| e.to_string())?;''')
sub(B, '''    if a.len() < 7 || a.len() > 9 {''', '''    if a.len() < 7 || a.len() > 10 {''')
sub(B, '''            return Err("options: bridge_urban, lineage=GROWTH_SUMMARY,BASE_MANIFEST".into());''', '''            return Err("options: bridge_urban, bus_detour, lineage=GROWTH_SUMMARY,BASE_MANIFEST".into());''')
print("patched l4 bin")
