//! Q08 S3 diagnostic. A car keeps its first and last directed cell as in the
//! departure router. Delete both directions of the closed bridge. Reachability
//! is independent of reported costs and congestion. A positive result does not
//! imply the actual policy would accept the path or that it has spare capacity.
use metroflow_control::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

const MAN: &str = "22ce4f7d543307e3cdf06d14699450124a3bdf29cf56ce84b955684b2f78da4a";
const CSV: &str = "f82f994a81dcf38ec20b09c497525e8d8623acfe660e743b1b5a65f31c056d1b";
const HEADER:&str="id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered";
const CLOSED: [usize; 2] = [2, 3];

type Graph = Vec<Vec<usize>>;
fn search(graph: &Graph, start: usize, ok: &[bool]) -> Vec<bool> {
    let mut seen = vec![false; graph.len()];
    if !ok[start] {
        return seen;
    }
    let mut q = VecDeque::from([start]);
    seen[start] = true;
    while let Some(u) = q.pop_front() {
        for &v in &graph[u] {
            if ok[v] && !seen[v] {
                seen[v] = true;
                q.push_back(v);
            }
        }
    }
    seen
}

struct Network {
    turns: Graph,
    relaxed: Graph,
    fit: Vec<bool>,
    edges: usize,
}
fn network(s: &Value) -> Result<Network> {
    let links: Vec<String> =
        serde_json::from_value(s["link_ids"].clone()).map_err(|e| e.to_string())?;
    let arcs: Vec<(String, String, String)> =
        serde_json::from_value(s["route_arcs"].clone()).map_err(|e| e.to_string())?;
    let turns: Vec<(String, String)> =
        serde_json::from_value(s["allowed_turns"].clone()).map_err(|e| e.to_string())?;
    let n = links.len();
    let key: BTreeMap<_, _> = links
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i))
        .collect();
    require(
        n >= 4
            && key.len() == n
            && arcs.len() == n
            && s["class_names"][0] == "car"
            && links[0] == "b2274-13447|0"
            && links[1] == "b2274-13447|1"
            && links[2] == "b833-13394|0"
            && links[3] == "b833-13394|1"
            && s["windows"] == json!([[2, 25200., 36000., 0.], [3, 25200., 36000., 0.]]),
        "unexpected closure or links",
    )?;
    let idx = |id: &str| {
        key.get(id)
            .copied()
            .ok_or_else(|| format!("unknown cell {id}"))
    };
    let mut tails: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut endpoints = vec![("", ""); n];
    for (id, a, b) in &arcs {
        let i = idx(id)?;
        require(
            !a.is_empty() && !b.is_empty() && endpoints[i] == ("", ""),
            "duplicate or empty arc",
        )?;
        endpoints[i] = (a.as_str(), b.as_str());
        tails.entry(a).or_default().push(i);
    }
    let relaxed = endpoints
        .iter()
        .map(|(_, head)| tails.get(head).cloned().unwrap_or_default())
        .collect();
    let mut succ = vec![Vec::new(); n];
    for (a, b) in &turns {
        let (i, j) = (idx(a)?, idx(b)?);
        require(endpoints[i].1 == endpoints[j].0, "nonincident turn")?;
        succ[i].push(j);
    }
    for row in &mut succ {
        row.sort_unstable();
        row.dedup();
    }
    let fp = s["classes"][0][12].as_f64().ok_or("car footprint")?;
    let groups = s["groups"].as_array().ok_or("groups")?;
    require(groups.len() == n && fp > 0., "invalid storage data")?;
    let fit = groups
        .iter()
        .map(|g| {
            g[4].as_f64()
                .map(|x| x + 1e-9 >= fp)
                .ok_or("storage".to_string())
        })
        .collect::<Result<_>>()?;
    Ok(Network {
        edges: succ.iter().map(Vec::len).sum(),
        turns: succ,
        relaxed,
        fit,
    })
}

#[derive(Default)]
struct Cohort {
    n: usize,
    endpoint: usize,
    legal: usize,
    fits: usize,
    relaxed: usize,
    via_other_required: usize,
    unique: BTreeSet<(usize, usize)>,
    feasible: BTreeSet<(usize, usize)>,
}
impl Cohort {
    fn record(&mut self, src: usize, dst: usize, t: &Reach) {
        self.n += 1;
        self.unique.insert((src, dst));
        self.endpoint += usize::from(CLOSED.contains(&src) || CLOSED.contains(&dst));
        self.legal += usize::from(t.legal[dst]);
        self.fits += usize::from(t.fits[dst]);
        self.relaxed += usize::from(t.relaxed[dst]);
        self.via_other_required += usize::from(t.fits[dst] && !t.no_bridges[dst]);
        if t.fits[dst] {
            self.feasible.insert((src, dst));
        }
    }
    fn report(&self) -> Value {
        json!({"cars":self.n,"distinct_cell_pairs":self.unique.len(),"pairs_with_storage_feasible_detour":self.feasible.len(),"closed_first_or_last_cell":self.endpoint,"legal_detour":self.legal,"storage_feasible_detour":self.fits,"feasible_only_via_other_bridge":self.via_other_required,"reachable_ignoring_turn_restrictions":self.relaxed,"unreachable_even_ignoring_turn_restrictions":self.n-self.relaxed})
    }
}
struct Reach {
    open: Vec<bool>,
    legal: Vec<bool>,
    fits: Vec<bool>,
    relaxed: Vec<bool>,
    no_bridges: Vec<bool>,
}
impl Network {
    fn reach(&self, src: usize) -> Reach {
        let n = self.turns.len();
        let mut permit = vec![true; n];
        let open = search(&self.turns, src, &permit);
        for i in CLOSED {
            permit[i] = false;
        }
        let legal = search(&self.turns, src, &permit);
        let relaxed = search(&self.relaxed, src, &permit);
        for (p, f) in permit.iter_mut().zip(&self.fit) {
            *p &= *f;
        }
        let fits = search(&self.turns, src, &permit);
        permit[0] = false;
        permit[1] = false;
        let no_bridges = search(&self.turns, src, &permit);
        Reach {
            open,
            legal,
            fits,
            relaxed,
            no_bridges,
        }
    }
}

fn check(man: &Path, csv: &Path) -> Result<Value> {
    require(
        file_sha(man)? == MAN && file_sha(csv)? == CSV,
        "expected frozen S3 manifest and static trip table",
    )?;
    let g = network(&read_json(man)?["static"])?;
    let n = g.turns.len();
    let mut lines = BufReader::new(File::open(csv).map_err(|e| e.to_string())?).lines();
    require(
        lines
            .next()
            .transpose()
            .map_err(|e| e.to_string())?
            .as_deref()
            == Some(HEADER),
        "trip header",
    )?;
    let mut requests: BTreeMap<usize, Vec<(usize, bool)>> = BTreeMap::new();
    for i in 0..28613 {
        let line = lines
            .next()
            .ok_or("missing car")?
            .map_err(|e| e.to_string())?;
        let p: Vec<_> = line.split(',').collect();
        require(
            p.len() == 18
                && p[0].parse::<usize>() == Ok(i)
                && p[1] == "0"
                && p[3] == p[4]
                && p[7] == "0"
                && p[8] == "0"
                && p[13] == p[14],
            "invalid original car",
        )?;
        if p[13] == "0" {
            continue;
        }
        let (src, dst) = (
            p[5].parse::<usize>().map_err(|e| e.to_string())?,
            p[6].parse::<usize>().map_err(|e| e.to_string())?,
        );
        let r = p[9].parse::<f64>().map_err(|e| e.to_string())?;
        require(
            src < n && dst < n && r.is_finite() && matches!(p[13], "1" | "2" | "3"),
            "bad OD or mask",
        )?;
        requests
            .entry(src)
            .or_default()
            .push((dst, (25200.0..36000.).contains(&r)));
    }
    let mut all = Cohort::default();
    let mut peak = Cohort::default();
    for (&src, dests) in &requests {
        let reach = g.reach(src);
        for &(dst, during) in dests {
            require(
                reach.open[dst]
                    && (!reach.legal[dst] || reach.relaxed[dst])
                    && (!reach.fits[dst] || reach.legal[dst]),
                "unreachable original pair or inconsistent graph",
            )?;
            all.record(src, dst, &reach);
            if during {
                peak.record(src, dst, &reach);
            }
        }
    }
    require(all.n == 770 && peak.n == 575, "cohort mismatch")?;
    require(
        file_sha(man)? == MAN && file_sha(csv)? == CSV,
        "input changed",
    )?;
    Ok(
        json!({"schema":"metroflow_bridge_paths_v1","manifest_sha256":MAN,"static_trips_sha256":CSV,"directed_cells":n,"legal_turns":g.edges,"distinct_origins":requests.len(),"storage_ineligible_cells":g.fit.iter().filter(|&&x|!x).count(),"removed":[2,3],"other_bridge":[0,1],"original_bridge":all.report(),"original_bridge_released_during_closure":peak.report(),
 "scope":"Reachability after deleting both b833-13394 cells, with original directed first and last cells fixed. Every selected pair is reachable with all links open. Relaxed turns allow any head-to-tail movement. Feasibility uses unit car footprint and permanent storage, not observed spare room, waiting, routing costs or optimality."}),
    )
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args_os().collect();
    require(
        a.len() == 3,
        "usage: metroflow-bridge-paths CLOSURE_MANIFEST STATIC_CSV",
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(&check(Path::new(&a[1]), Path::new(&a[2]))?)
            .map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn forbidden_turn_is_not_a_route() {
        let g = Network {
            turns: vec![vec![2], vec![5], vec![5], vec![], vec![0], vec![]],
            relaxed: vec![vec![2, 1], vec![5], vec![5], vec![], vec![0], vec![]],
            fit: vec![true; 6],
            edges: 4,
        };
        let t = g.reach(4);
        assert!(t.open[5] && t.relaxed[5] && !t.legal[5] && !t.fits[5]);
        assert!(!g.reach(2).legal[5]);
    }
    #[test]
    fn alternative_bridge_requires_class_storage() {
        let turns = vec![vec![5], vec![], vec![5], vec![], vec![2, 0], vec![4]];
        let mut g = Network {
            turns: turns.clone(),
            relaxed: turns,
            fit: vec![true; 6],
            edges: 5,
        };
        let t = g.reach(4);
        assert!(t.fits[5] && !t.no_bridges[5]);
        g.fit[0] = false;
        let t = g.reach(4);
        assert!(t.legal[5] && !t.fits[5]);
        assert!(!t.fits[2]);
    }
    #[test]
    fn directed_order_and_repeated_od() {
        let turns = vec![vec![5], vec![], vec![5], vec![], vec![2, 0], vec![]];
        let g = Network {
            turns: turns.clone(),
            relaxed: turns,
            fit: vec![true; 6],
            edges: 4,
        };
        assert!(!g.reach(5).open[4]);
        let mut c = Cohort::default();
        for _ in 0..3 {
            c.record(4, 5, &g.reach(4));
        }
        assert_eq!(c.fits, 3);
        assert_eq!(c.feasible.len(), 1);
    }
}
