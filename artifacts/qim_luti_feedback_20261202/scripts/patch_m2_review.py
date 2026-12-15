#!/usr/bin/env python3
"""Repairs after the two independent reviews of the LUTI round (see the report, Section L).
usage: patch_m2_review.py WORKTREE"""
import pathlib, re, subprocess, sys

WT = pathlib.Path(sys.argv[1])
W = WT / 'crates/metroflow-rust/src'
S = pathlib.Path(__file__).resolve().parent


def sub(path, old, new, count=1):
    p = W / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f'{path}: expected {count} of {old[:80]!r}, found {n}')
    p.write_text(t.replace(old, new))


# 1. v1_road.rs: the frozen lane's `rates` back to its original text; `rates_w` stays as a copy.
base = subprocess.run(['git', '-C', str(WT), 'show', '10ed737d:crates/metroflow-rust/src/v1_road.rs'], capture_output=True, text=True, check=True).stdout
cur = (W / 'v1_road.rs').read_text()
i = cur.index('    /// `rates` with the node-model weight of every head')
j = cur.index('\n    }\n', i) + len('\n    }\n')
rates_w = cur[i:j]
k0 = base.index('    pub(crate) fn rates(') if '    pub(crate) fn rates(' in base else base.index('    fn rates(')
k1 = base.index('\n    }\n', k0) + len('\n    }\n')
new = base[:k1] + rates_w + base[k1:]
(W / 'v1_road.rs').write_text(new)
print('v1_road: rates restored, rates_w kept')

# 2. transit_plan.rs: design-based upgrade costs, budget edge cases.
(W / 'transit_plan.rs').write_text((S / 'm2/transit_plan.rs').read_text())

# 3. qim_mm_prepare.rs
P = 'qim_mm_prepare.rs'
sub(P, 'pub const MM_INPUT_SCHEMA: &str = "qim_multimodal_input_v1";',
    'pub const MM_INPUT_SCHEMA: &str = "qim_multimodal_input_v1";\n'
    '/// Schema of inputs with bus detours (a binary that predates detours refuses them).\n'
    'pub const MM_INPUT_SCHEMA_DETOUR: &str = "qim_multimodal_input_v1+bus_detour";\n'
    '/// Arterial service periods (start, end, headway s): base and high frequency.\n'
    'pub const ARTERIAL_BASE_PERIODS: [(f64, f64, f64); 5] = [(21600., 23400., 1200.), (23400., 34200., 600.), (34200., 57600., 1200.), (57600., 70200., 600.), (70200., 79200., 1200.)];\n'
    'pub const ARTERIAL_HIGH_PERIODS: [(f64, f64, f64); 5] = [(21600., 23400., 600.), (23400., 34200., 300.), (34200., 57600., 600.), (57600., 70200., 300.), (70200., 79200., 600.)];')
sub(P, 'fn departures(periods: &[(f64, f64, f64)]) -> Vec<f64> {', '/// Departure times of a timetable built from service periods.\npub fn departures(periods: &[(f64, f64, f64)]) -> Vec<f64> {')
sub(P, '    let base_periods = [(21600., 23400., 1200.), (23400., 34200., 600.), (34200., 57600., 1200.), (57600., 70200., 600.), (70200., 79200., 1200.)];\n'
       '    let high_periods = [(21600., 23400., 600.), (23400., 34200., 300.), (34200., 57600., 600.), (57600., 70200., 300.), (70200., 79200., 600.)];',
    '    let (base_periods, high_periods) = (ARTERIAL_BASE_PERIODS, ARTERIAL_HIGH_PERIODS);')
sub(P, '''                if c == 0 {
                    return Err(bad("arterial-targeted:N with a chain number N >= 1"));''', '''                if c == 0 || c > 64 {
                    return Err(bad("arterial-targeted:N with a chain number 1 <= N <= 64"));''')
sub(P, '''            let keep: Vec<usize> = (0..arcs.len()).filter(|&i| net.link_ix.get(arcs[i].0.as_str()).map_or(false, |c| !closed.contains(c))).collect();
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
            }''', '''            // Cell-to-cell search under the manifest's turn restrictions on open cells: the detour
            // starts with a legal turn from the previous leg's last cell (any cell leaving the stop
            // for a line's first leg) and ends with a cell from which the turn into the next leg's
            // first cell is legal (any cell reaching the stop for the last leg): the same junction
            // rule as for regular legs. Cost: the bus traversal time of the cells. Exhaustive.
            let nl = net.length.len();
            let mut succ: Vec<Vec<usize>> = vec![Vec::new(); nl];
            for &(x, y) in &net.turns {
                if x < nl && y < nl && !closed.contains(&x) && !closed.contains(&y) {
                    succ[x].push(y);
                }
            }
            for v in succ.iter_mut() {
                v.sort_unstable();
            }
            let time = |c: usize| net.length[c] / net.bus_mps.min(net.speed[c]);
            for (li, l) in lines.iter().enumerate() {
                for (k, leg) in l.legs.iter().enumerate() {
                    if !leg.iter().any(|c| closed.contains(c)) {
                        continue;
                    }
                    let (a, b) = (ids[l.stops[k]], ids[l.stops[k + 1]]);
                    let prev = if k > 0 { l.legs[k - 1].last().copied() } else { None };
                    let next = l.legs.get(k + 1).map(|x| x[0]);
                    let starts: Vec<usize> = match prev {
                        Some(p) => succ[p].iter().copied().filter(|&c| net.tail[c] == a).collect(),
                        None => (0..nl).filter(|&c| !closed.contains(&c) && net.tail[c] == a).collect(),
                    };
                    let is_end = |c: usize| net.head[c] == b && next.map_or(true, |q| net.turns.contains(&(c, q)));
                    let mut dist = vec![f64::INFINITY; nl];
                    let mut from = vec![usize::MAX; nl];
                    let mut heap = std::collections::BinaryHeap::new();
                    for &c in &starts {
                        dist[c] = time(c);
                        heap.push(std::cmp::Reverse((dist[c].to_bits(), c)));
                    }
                    let mut end = None;
                    while let Some(std::cmp::Reverse((d, c))) = heap.pop() {
                        if d != dist[c].to_bits() {
                            continue;
                        }
                        if is_end(c) {
                            end = Some(c);
                            break;
                        }
                        for &y in &succ[c] {
                            let nd = dist[c] + time(y);
                            if nd < dist[y] {
                                dist[y] = nd;
                                from[y] = c;
                                heap.push(std::cmp::Reverse((nd.to_bits(), y)));
                            }
                        }
                    }
                    let path = end.map(|mut c| {
                        let mut p = vec![c];
                        while from[c] != usize::MAX {
                            c = from[c];
                            p.push(c);
                        }
                        p.reverse();
                        p
                    });
                    match path {
                        Some(cells) if net.check_leg(&cells, a, b).is_ok() && !cells.iter().any(|c| closed.contains(c)) => detours[li].push((k, cells)),
                        _ => interrupted[li].push(k),
                    }
                }
            }''')
sub(P, '''    if detour {
        out["closures"] = json!(closures);''', '''    if detour {
        out["schema"] = json!(MM_INPUT_SCHEMA_DETOUR);
        out["closures"] = json!(closures);''')
sub(P, '|| input["schema"] != MM_INPUT_SCHEMA', '|| (input["schema"] != MM_INPUT_SCHEMA && input["schema"] != MM_INPUT_SCHEMA_DETOUR)')
print('prepare patched')

# 4. v1_qim_mm.rs: detour junction rule at load; passenger-km, place-km and bus-km as driven.
M = 'v1_qim_mm.rs'
sub(M, '''                    || leg.windows(2).any(|w| !turns.contains(&(w[0], w[1]))) || detour[k].is_some()''',
    '''                    || leg.windows(2).any(|w| !turns.contains(&(w[0], w[1]))) || detour[k].is_some()
                    || (k > 0 && !turns.contains(&(*l.legs[k - 1].last().unwrap(), leg[0])))
                    || (k + 2 < n && !turns.contains(&(*leg.last().unwrap(), l.legs[k + 1][0])))''')
sub(M, '''            _ => line.tags[pos as usize],
        };
        let load = rs.onboard.len();''', '''            _ => line.tags[pos as usize],
        };
        let load = rs.onboard.len();
        // A detoured leg carries its riders over the detour's road length (passenger-km as driven).
        if tag != line.tags[pos as usize] {
            let len: f64 = self.road.qim_path_ext(&self.road_state.extra_routes, tag).iter().map(|&c| self.road.qim_cell_length(c)).sum();
            let extra = len - line.leg_m[pos as usize];
            mm.runs[run as usize].pass_m += load as f64 * extra;
        }''')
sub(M, '''        // Transit service by line.
        let mut lines = Vec::new();
        for (li, l) in mm.net.lines.iter().enumerate() {''', '''        // Driven length of detoured legs that left the road, per run: detour road length minus the
        // scheduled leg length (bus-km and place-km as driven).
        let ext_d = self.road_state.extra_routes.clone();
        let mut run_extra_m: std::collections::HashMap<u32, f64> = std::collections::HashMap::new();
        for v in self.vtrips.iter().filter(|v| v.mode == 2 && v.exit.is_finite()) {
            let l = &mm.net.lines[mm.net.run_line[v.run as usize] as usize];
            if l.detour.get(v.leg as usize).copied().flatten() == Some(v.tag) {
                let len: f64 = self.road.qim_path_ext(&ext_d, v.tag).iter().map(|&c| self.road.qim_cell_length(c)).sum();
                *run_extra_m.entry(v.run).or_default() += len - l.leg_m[v.leg as usize];
            }
        }
        // Transit service by line.
        let mut lines = Vec::new();
        for (li, l) in mm.net.lines.iter().enumerate() {''')
sub(M, '''            let place_m = done.len() as f64 * l.capacity as f64 * len_m;''', '''            let extra_all: f64 = l.runs.iter().map(|r| run_extra_m.get(&(*r as u32)).copied().unwrap_or(0.)).sum();
            let extra_done: f64 = l.runs.iter().filter(|r| mm.runs[**r as usize].done).map(|r| run_extra_m.get(&(*r as u32)).copied().unwrap_or(0.)).sum();
            let place_m = done.len() as f64 * l.capacity as f64 * len_m + l.capacity as f64 * extra_done;''')
sub(M, '''                "actual_bus_km": rs.iter().map(|r| if r.done { len_m } else { l.leg_m.iter().take((r.next as usize).saturating_sub(1)).sum::<f64>() }).sum::<f64>() / 1000.,''',
    '''                "actual_bus_km": (rs.iter().map(|r| if r.done { len_m } else { l.leg_m.iter().take((r.next as usize).saturating_sub(1)).sum::<f64>() }).sum::<f64>() + extra_all) / 1000.,
                "detour_extra_bus_km": extra_all / 1000.,''')
print('mm patched')

# 5. v1_qim_road.rs: a non-finite offer is refused before the step-start clamp.
sub('v1_qim_road.rs', '''                let ready = a.target.max(t);
                if !ready.is_finite() || ready > latest + 1e-9 || ready + 1e-9 < a.birth {''', '''                let ready = a.target.max(t);
                if !a.target.is_finite() || !ready.is_finite() || ready > latest + 1e-9 || ready + 1e-9 < a.birth {''')
print('road patched')
