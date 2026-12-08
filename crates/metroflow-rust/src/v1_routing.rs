//! Persistent f64 counterpart of active_suffix.routing.candidate_paths.
//! Link IDs are ranked lexicographically; heap ordering and expansion counting
//! preserve the Python oracle, including its loopless physical-node constraint.
#[cfg(feature="python-extension")]
use pyo3::prelude::*;
use crate::core_error::{CoreError,CoreResult};
use rayon::prelude::*;
use std::cmp::Ordering;
use std::sync::Arc;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};

#[derive(Clone)]
struct Distance(f64, usize);
impl PartialEq for Distance {
    fn eq(&self, o: &Self) -> bool {
        self.0 == o.0 && self.1 == o.1
    }
}
impl Eq for Distance {}
impl Ord for Distance {
    fn cmp(&self, o: &Self) -> Ordering {
        o.0.partial_cmp(&self.0)
            .unwrap()
            .then_with(|| o.1.cmp(&self.1))
    }
}
impl PartialOrd for Distance {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[derive(Clone)]
struct Candidate {
    estimate: f64,
    cost: f64,
    path: Vec<usize>,
    visited: Vec<usize>,
}
impl PartialEq for Candidate {
    fn eq(&self, o: &Self) -> bool {
        self.estimate == o.estimate
            && self.cost == o.cost
            && self.path == o.path
            && self.visited == o.visited
    }
}
impl Eq for Candidate {}
impl Ord for Candidate {
    fn cmp(&self, o: &Self) -> Ordering {
        o.estimate
            .partial_cmp(&self.estimate)
            .unwrap()
            .then_with(|| o.cost.partial_cmp(&self.cost).unwrap())
            .then_with(|| o.path.cmp(&self.path))
            .then_with(|| o.visited.cmp(&self.visited))
    }
}
impl PartialOrd for Candidate {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

#[cfg_attr(feature="python-extension", pyclass)]
pub struct V1RoutingGraph {
    ids: Vec<String>,
    heads: Vec<String>,
    // Sorted node ranks preserve the former String lexicographic tie-break.
    node_ranks: HashMap<String, usize>,
    head_ranks: Vec<usize>,
    costs: Vec<f64>,
    outgoing: HashMap<String, Vec<usize>>,
    successors: Vec<Vec<usize>>,
    predecessors: Vec<Vec<usize>>,
    potentials: HashMap<String, Arc<Vec<f64>>>,
    lru: VecDeque<String>,
    max_destinations: usize,
    builds: usize,
}

impl V1RoutingGraph {
    fn potential_readonly(&self, destination: &str) -> Vec<f64> {
        let mut values = vec![f64::INFINITY; self.ids.len()];
        let mut heap = BinaryHeap::new();
        for (i, head) in self.heads.iter().enumerate() {
            if head == destination && self.costs[i].is_finite() {
                values[i] = self.costs[i];
                heap.push(Distance(values[i], i));
            }
        }
        while let Some(Distance(value, j)) = heap.pop() {
            if value != values[j] {
                continue;
            }
            for &i in &self.predecessors[j] {
                let alt = self.costs[i] + value;
                if alt < values[i] {
                    values[i] = alt;
                    heap.push(Distance(alt, i));
                }
            }
        }
        values
    }

    fn potential(&mut self, destination: &str) -> Arc<Vec<f64>> {
        if let Some(values) = self.potentials.get(destination) {
            self.lru.retain(|d| d != destination);
            self.lru.push_back(destination.to_owned());
            return values.clone();
        }
        self.builds += 1;
        let values = Arc::new(self.potential_readonly(destination));
        if self.max_destinations > 0 {
            if self.lru.len() == self.max_destinations {
                if let Some(old) = self.lru.pop_front() {
                    self.potentials.remove(&old);
                }
            }
            self.lru.push_back(destination.to_owned());
            self.potentials
                .insert(destination.to_owned(), values.clone());
        }
        values
    }

    fn search_with_potential(
        &self,
        origin: &str,
        destination: &str,
        values: &[f64],
        k: usize,
        expansion_budget: usize,
    ) -> (Vec<Vec<String>>, usize, bool) {
        let mut heap = BinaryHeap::new();
        let Some(&origin_rank) = self.node_ranks.get(origin) else {
            return (Vec::new(), 0, false);
        };
        for &i in self.outgoing.get(origin).into_iter().flatten() {
            if values[i].is_finite() {
                heap.push(Candidate {
                    estimate: values[i],
                    cost: self.costs[i],
                    path: vec![i],
                    visited: vec![origin_rank, self.head_ranks[i]],
                });
            }
        }
        let mut found = Vec::new();
        let mut expanded = 0;
        while !heap.is_empty() && expanded < expansion_budget && found.len() < k {
            let current = heap.pop().unwrap();
            expanded += 1;
            let i = *current.path.last().unwrap();
            if self.heads[i] == destination {
                found.push(current.path.iter().map(|&n| self.ids[n].clone()).collect());
                continue;
            }
            for &j in &self.successors[i] {
                if current.visited.contains(&self.head_ranks[j]) || !values[j].is_finite() {
                    continue;
                }
                let mut path = current.path.clone();
                path.push(j);
                let mut visited = current.visited.clone();
                visited.push(self.head_ranks[j]);
                heap.push(Candidate {
                    estimate: current.cost + values[j],
                    cost: current.cost + self.costs[j],
                    path,
                    visited,
                });
            }
        }
        let truncated = !heap.is_empty() && expanded >= expansion_budget && found.len() < k;
        (found, expanded, truncated)
    }

    /// Theorem R03.2: Precompute unique destination potentials in parallel, then solve
    /// all unique `(origin, destination)` loopless `k=1` A* queries in parallel with
    /// exact `Candidate::cmp` tie-breaking. Results are bit-identical to sequential
    /// `search_inner(origin, destination, 1, expansion_budget)`.
    pub fn solve_pairs_k1_parallel(
        &self,
        pairs: &[(String, String)],
        expansion_budget: usize,
    ) -> HashMap<(String, String), Option<Vec<String>>> {
        if pairs.is_empty() {
            return HashMap::new();
        }
        let mut dests: Vec<&str> = pairs.iter().map(|(_, d)| d.as_str()).collect();
        dests.sort_unstable();
        dests.dedup();
        let potentials: HashMap<&str, Vec<f64>> = dests
            .par_iter()
            .map(|&d| (d, self.potential_readonly(d)))
            .collect();

        let mut unique_pairs: Vec<(&str, &str)> =
            pairs.iter().map(|(o, d)| (o.as_str(), d.as_str())).collect();
        unique_pairs.sort_unstable();
        unique_pairs.dedup();

        unique_pairs
            .par_iter()
            .map(|&(o, d)| {
                let values = &potentials[d];
                let (found, _, _) = self.search_with_potential(o, d, values, 1, expansion_budget);
                let path = found.into_iter().next().filter(|p| !p.is_empty());
                ((o.to_owned(), d.to_owned()), path)
            })
            .collect()
    }

    #[cfg(feature = "native-cli")]
    pub fn from_arcs(
        arcs: Vec<(String, String, String)>,
        costs: Vec<f64>,
        allowed_turns: Option<Vec<(String, String)>>,
        max_destinations: usize,
    ) -> CoreResult<Self> {
        Self::new(arcs, costs, allowed_turns, max_destinations)
    }

    #[cfg(feature = "native-cli")]
    pub fn search_k1_seq(
        &mut self,
        origin: &str,
        destination: &str,
        expansion_budget: usize,
    ) -> Option<Vec<String>> {
        let (found, _, _) = self
            .search_inner(origin, destination, 1, expansion_budget)
            .expect("k=1 valid");
        found.into_iter().next().filter(|p| !p.is_empty())
    }
}

impl V1RoutingGraph {
    pub(crate) fn search_inner(
        &mut self,
        origin: &str,
        destination: &str,
        k: usize,
        expansion_budget: usize,
    ) -> Result<(Vec<Vec<String>>, usize, bool), String> {
        if k == 0 {
            return Err("invalid route search budget".to_owned());
        }
        let values = self.potential(destination);
        Ok(self.search_with_potential(origin, destination, &values, k, expansion_budget))
    }
}

crate::optional_binding::optional_pymethods!(V1RoutingGraph,
    [
    #[new]
    #[pyo3(signature = (arcs, costs, allowed_turns=None, max_destinations=8))]
    ] {
    pub(crate) fn new(
        arcs: Vec<(String, String, String)>,
        costs: Vec<f64>,
        allowed_turns: Option<Vec<(String, String)>>,
        max_destinations: usize,
    ) -> CoreResult<Self> {
        if arcs.len() != costs.len() {
            return Err(CoreError::value("one cost per arc required"));
        }
        if costs.iter().any(|v| v.is_nan() || *v < 0.0) {
            return Err(CoreError::value(
                "costs must be nonnegative seconds, +infinity means unavailable",
            ));
        }
        let mut rows: Vec<_> = arcs.into_iter().zip(costs).collect();
        rows.sort_by(|a, b| a.0 .0.cmp(&b.0 .0));
        if rows.windows(2).any(|w| w[0].0 .0 == w[1].0 .0) {
            return Err(CoreError::value("duplicate links"));
        }
        let ids: Vec<_> = rows.iter().map(|r| r.0 .0.clone()).collect();
        let heads: Vec<_> = rows.iter().map(|r| r.0 .2.clone()).collect();
        let costs = rows.iter().map(|r| r.1).collect();
        let mut nodes:Vec<_>=rows.iter().flat_map(|r|[r.0.1.clone(),r.0.2.clone()]).collect();
        nodes.sort_unstable();nodes.dedup();
        let node_ranks:HashMap<_,_>=nodes.into_iter().enumerate().map(|(i,s)|(s,i)).collect();
        let head_ranks=heads.iter().map(|h|node_ranks[h]).collect();
        let mut outgoing: HashMap<String, Vec<usize>> = HashMap::new();
        for (i, r) in rows.iter().enumerate() {
            outgoing.entry(r.0 .1.clone()).or_default().push(i);
        }
        let allowed: Option<HashSet<_>> = allowed_turns.map(|v| v.into_iter().collect());
        let mut successors = vec![Vec::new(); rows.len()];
        let mut predecessors = vec![Vec::new(); rows.len()];
        for (i, row) in rows.iter().enumerate() {
            for &j in outgoing.get(&row.0 .2).into_iter().flatten() {
                let legal = match &allowed {
                    Some(a) => a.contains(&(ids[i].clone(), ids[j].clone())),
                    None => heads[j] != row.0 .1,
                };
                if legal {
                    successors[i].push(j);
                    predecessors[j].push(i);
                }
            }
        }
        Ok(Self {
            ids,
            heads,
            node_ranks,
            head_ranks,
            costs,
            outgoing,
            successors,
            predecessors,
            potentials: HashMap::new(),
            lru: VecDeque::new(),
            max_destinations,
            builds: 0,
        })
    }
    }
    [
    #[pyo3(signature = (origin, destination, k=3, expansion_budget=2000))]
    ] {


    #[cfg(feature="python-extension")]
    fn search(
        &mut self,
        py: Python<'_>,
        origin: &str,
        destination: &str,
        k: usize,
        expansion_budget: usize,
    ) -> CoreResult<(Vec<Vec<String>>, usize, bool)> {
        py.allow_threads(|| self.search_inner(origin, destination, k, expansion_budget))
            .map_err(CoreError::value)
    }
    }
    [
    #[getter]
    ] {


    fn cached_destinations(&self) -> Vec<String> {
        self.lru.iter().cloned().collect()
    }
    }
    [
    #[getter]
    ] {

    fn potential_builds(&self) -> usize {
        self.builds
    }
    }
    [
    #[pyo3(signature = (endpoints, k=3, expansion_budget=2000))]
    ] {


    #[cfg(feature="python-extension")]
    fn search_batch(
        &mut self,
        py: Python<'_>,
        endpoints: Vec<(String, String)>,
        k: usize,
        expansion_budget: usize,
    ) -> CoreResult<Vec<(Vec<Vec<String>>, usize, bool)>> {
        if k == 0 {
            return Err(CoreError::value("invalid route search budget"));
        }
        py.allow_threads(|| {
            endpoints
                .iter()
                .map(|(origin, destination)| {
                    self.search_inner(origin, destination, k, expansion_budget)
                })
                .collect::<Result<Vec<_>, String>>()
        })
        .map_err(CoreError::value)
    }
    }
);

#[cfg(test)]
mod pure_routing_tests {
    use super::*;
    #[test]
    fn potential_reuses_storage_and_lexical_path_ties() {
        let arcs=vec![("e0","origin","n2"),("e1","origin","n10"),("e2","n2","dest"),("e3","n10","dest"),("e4","n2","origin")].into_iter().map(|(a,b,c)|(a.into(),b.into(),c.into())).collect();
        let mut g=V1RoutingGraph::new(arcs,vec![1.;5],None,2).unwrap();
        let a=g.potential("dest");let b=g.potential("dest");
        assert!(Arc::ptr_eq(&a,&b));assert_eq!(g.builds,1);
        assert!(g.node_ranks["n10"]<g.node_ranks["n2"]);
        let (paths,_,truncated)=g.search_inner("origin","dest",2,2000).unwrap();
        assert_eq!(paths,vec![vec!["e0","e2"],vec!["e1","e3"]]);assert!(!truncated);
        assert_eq!(g.search_inner("absent","dest",1,2000).unwrap(),(vec![],0,false));
    }
}
