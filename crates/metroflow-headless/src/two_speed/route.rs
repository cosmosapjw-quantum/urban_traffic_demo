//! Loopless path search with the legacy node-name tie rule and edge order.
use super::{Link, Result};
use serde::Serialize;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};
#[derive(Clone, Copy, Debug)]
struct Item {
    cost: f64,
    node: usize,
}
impl Eq for Item {}
impl PartialEq for Item {
    fn eq(&self, b: &Self) -> bool {
        self.cmp(b) == Ordering::Equal
    }
}
impl Ord for Item {
    fn cmp(&self, b: &Self) -> Ordering {
        b.cost.total_cmp(&self.cost).then(b.node.cmp(&self.node))
    }
}
impl PartialOrd for Item {
    fn partial_cmp(&self, b: &Self) -> Option<Ordering> {
        Some(self.cmp(b))
    }
}
#[derive(Clone, Debug)]
struct Candidate {
    cost: f64,
    path: Vec<usize>,
}
impl Eq for Candidate {}
impl PartialEq for Candidate {
    fn eq(&self, b: &Self) -> bool {
        self.cmp(b) == Ordering::Equal
    }
}
impl Ord for Candidate {
    fn cmp(&self, b: &Self) -> Ordering {
        b.cost.total_cmp(&self.cost).then(b.path.cmp(&self.path))
    }
}
impl PartialOrd for Candidate {
    fn partial_cmp(&self, b: &Self) -> Option<Ordering> {
        Some(self.cmp(b))
    }
}
pub(super) struct Graph {
    nodes: BTreeMap<String, usize>,
    ends: Vec<(usize, usize)>,
    out: Vec<Vec<usize>>,
    incoming: Vec<Vec<usize>>,
}
pub(super) struct Search {
    dist: Vec<f64>,
    prev: Vec<usize>,
    heap: BinaryHeap<Item>,
    ban_nodes: Vec<bool>,
    ban_edges: Vec<bool>,
}
impl Graph {
    pub fn new(links: &[Link]) -> Self {
        let set: BTreeSet<_> = links
            .iter()
            .flat_map(|e| [e.tail.clone(), e.head.clone()])
            .collect();
        let nodes: BTreeMap<_, _> = set.into_iter().enumerate().map(|(i, k)| (k, i)).collect();
        let ends: Vec<_> = links
            .iter()
            .map(|e| (nodes[&e.tail], nodes[&e.head]))
            .collect();
        let mut out = vec![vec![]; nodes.len()];
        let mut incoming = out.clone();
        for (i, &(u, v)) in ends.iter().enumerate() {
            out[u].push(i);
            incoming[v].push(i);
        }
        Self {
            nodes,
            ends,
            out,
            incoming,
        }
    }
    pub fn node(&self, name: &str) -> Result<usize> {
        self.nodes
            .get(name)
            .copied()
            .ok_or_else(|| format!("unknown endpoint {name}"))
    }
    pub fn workspace(&self) -> Search {
        Search {
            dist: vec![f64::INFINITY; self.nodes.len()],
            prev: vec![usize::MAX; self.nodes.len()],
            heap: BinaryHeap::with_capacity(self.ends.len() + 1),
            ban_nodes: vec![false; self.nodes.len()],
            ban_edges: vec![false; self.ends.len()],
        }
    }
    fn search(&self, s: usize, t: usize, c: &[f64], w: &mut Search) -> Option<Vec<usize>> {
        if w.ban_nodes[s] || w.ban_nodes[t] {
            return None;
        }
        w.dist.fill(f64::INFINITY);
        w.prev.fill(usize::MAX);
        w.heap.clear();
        w.dist[s] = 0.;
        w.heap.push(Item { cost: 0., node: s });
        while let Some(Item { cost, node: u }) = w.heap.pop() {
            if cost != w.dist[u] {
                continue;
            }
            if u == t {
                let mut p = vec![];
                let mut v = t;
                while v != s {
                    let e = w.prev[v];
                    if e == usize::MAX {
                        return None;
                    }
                    p.push(e);
                    v = self.ends[e].0;
                }
                p.reverse();
                return Some(p);
            }
            for &e in &self.out[u] {
                let v = self.ends[e].1;
                if w.ban_edges[e] || w.ban_nodes[v] || !c[e].is_finite() {
                    continue;
                }
                let d = cost + c[e];
                if d < w.dist[v] {
                    w.dist[v] = d;
                    w.prev[v] = e;
                    w.heap.push(Item { cost: d, node: v });
                }
            }
        }
        None
    }
    pub fn potential(&self, s: usize, t: usize, c: &[f64], w: &mut Search) -> f64 {
        // Reverse graph search exactly as the historical Python potential.
        w.dist.fill(f64::INFINITY);
        w.heap.clear();
        w.dist[t] = 0.;
        w.heap.push(Item { cost: 0., node: t });
        while let Some(Item { cost, node: v }) = w.heap.pop() {
            if cost != w.dist[v] {
                continue;
            }
            if v == s {
                return cost;
            }
            for &e in &self.incoming[v] {
                if !c[e].is_finite() {
                    continue;
                }
                let u = self.ends[e].0;
                let d = cost + c[e];
                if d < w.dist[u] {
                    w.dist[u] = d;
                    w.heap.push(Item { cost: d, node: u });
                }
            }
        }
        f64::INFINITY
    }
    pub fn paths(&self, s: usize, t: usize, c: &[f64], k: usize) -> Result<Vec<Vec<usize>>> {
        if !(1..=8).contains(&k)
            || c.len() != self.ends.len()
            || c.iter().any(|x| x.is_nan() || *x < 0.)
        {
            return Err("invalid route search".into());
        }
        let mut w = self.workspace();
        let Some(first) = self.search(s, t, c, &mut w) else {
            return Ok(vec![]);
        };
        let mut seen = BTreeSet::from([first.clone()]);
        let mut accepted = vec![first];
        let mut pending = BinaryHeap::<Candidate>::new();
        let mut calls = 1;
        while accepted.len() < k {
            let previous = accepted.last().unwrap();
            let mut vertices = vec![s];
            vertices.extend(previous.iter().map(|&e| self.ends[e].1));
            for i in 0..previous.len() {
                calls += 1;
                if calls > 512 {
                    return Err("route-search budget exhausted".into());
                }
                w.ban_nodes.fill(false);
                w.ban_edges.fill(false);
                for &v in &vertices[..i] {
                    w.ban_nodes[v] = true;
                }
                for p in &accepted {
                    if p.len() > i && p[..i] == previous[..i] {
                        w.ban_edges[p[i]] = true;
                    }
                }
                if let Some(tail) = self.search(vertices[i], t, c, &mut w) {
                    let mut path = previous[..i].to_vec();
                    path.extend(tail);
                    if seen.insert(path.clone()) {
                        pending.push(Candidate {
                            cost: path.iter().map(|&e| c[e]).sum(),
                            path,
                        });
                    }
                }
            }
            if let Some(p) = pending.pop() {
                accepted.push(p.path);
            } else {
                break;
            }
        }
        Ok(accepted)
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Wardrop {
    pub flows: Vec<f64>,
    pub mean_cost_s: f64,
    pub gap: f64,
    pub iterations: usize,
    pub converged: bool,
}
/// Separate static affine Beckmann oracle, not transient transport.
pub fn wardrop_affine(
    arcs: &[(String, String, f64, f64)],
    source: &str,
    destination: &str,
    demand: f64,
    max_iterations: usize,
    tolerance: f64,
) -> Result<Wardrop> {
    if !demand.is_finite()
        || demand <= 0.
        || !tolerance.is_finite()
        || tolerance < 0.
        || max_iterations == 0
        || arcs
            .iter()
            .any(|e| !(e.2 + e.3).is_finite() || e.2 < 0. || e.3 < 0.)
    {
        return Err("invalid Wardrop inputs".into());
    }
    let links: Vec<_> = arcs
        .iter()
        .enumerate()
        .map(|(i, e)| Link {
            key: i.to_string(),
            tail: e.0.clone(),
            head: e.1.clone(),
            length_m: 1.,
            speed_mps: 1.,
            capacity_vps: 1.,
            storage_veh: 1.,
        })
        .collect();
    let g = Graph::new(&links);
    let (s, t) = (g.node(source)?, g.node(destination)?);
    if s == t {
        return Err("zero path".into());
    }
    let mut w = g.workspace();
    let mut x = vec![0.; arcs.len()];
    let mut c: Vec<_> = arcs.iter().map(|e| e.2).collect();
    let p = g
        .search(s, t, &c, &mut w)
        .ok_or("unreachable Wardrop destination")?;
    for e in p {
        x[e] = demand;
    }
    let mut direction = vec![0.; x.len()];
    let mut iterations = 0;
    for i in 0..max_iterations {
        iterations = i + 1;
        for (j, e) in arcs.iter().enumerate() {
            c[j] = e.2 + e.3 * x[j];
            direction[j] = -x[j];
        }
        let p = g
            .search(s, t, &c, &mut w)
            .ok_or("unreachable Wardrop destination")?;
        for e in p {
            direction[e] += demand;
        }
        let gap = -c.iter().zip(&direction).map(|(c, d)| c * d).sum::<f64>();
        let objective = c.iter().zip(&x).map(|(c, x)| c * x).sum::<f64>();
        if gap / objective.max(1.) <= tolerance {
            break;
        }
        let curvature = arcs
            .iter()
            .zip(&direction)
            .map(|(e, d)| e.3 * d * d)
            .sum::<f64>();
        let step = if curvature > 0. {
            (gap / curvature).clamp(0., 1.)
        } else {
            1.
        };
        for (v, d) in x.iter_mut().zip(&direction) {
            *v += step * d;
        }
    }
    for (j, e) in arcs.iter().enumerate() {
        c[j] = e.2 + e.3 * x[j];
    }
    let p = g
        .search(s, t, &c, &mut w)
        .ok_or("unreachable Wardrop destination")?;
    let total = c.iter().zip(&x).map(|(c, x)| c * x).sum::<f64>();
    let gap = (total - demand * p.iter().map(|&e| c[e]).sum::<f64>()).max(0.) / total.max(1.);
    Ok(Wardrop {
        flows: x,
        mean_cost_s: total / demand,
        gap,
        iterations,
        converged: gap <= tolerance,
    })
}
