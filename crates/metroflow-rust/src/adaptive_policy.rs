//! Frozen nonnegative link-cost search on the legal turn graph.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Default)]
pub struct SearchScratch {
    labels: Vec<f64>,
    parent: Vec<usize>,
    heap: BinaryHeap<Reverse<(u64, usize)>>,
    work: (u64, u64, u64, usize),
}
impl SearchScratch {
    pub fn last_search_work(&self) -> (u64, u64, u64, usize) {
        self.work
    }
}

pub fn gain_margin(
    old: f64,
    new: f64,
    activity: f64,
    kappa: f64,
    absolute: f64,
    relative: f64,
) -> f64 {
    old - new - absolute.max(relative * old) * (1. + kappa * (1. - activity))
}

pub fn frozen_suffix(
    adjacency: &[Vec<usize>],
    costs: &[f64],
    start: usize,
    goal: usize,
    forbidden: &[bool],
    scratch: &mut SearchScratch,
) -> Option<(f64, Vec<usize>)> {
    let n = adjacency.len();
    scratch.work = (0, 0, 0, 0);
    if start >= n
        || goal >= n
        || costs.len() != n
        || forbidden.len() != n
        || !costs[start].is_finite()
        || costs[start] < 0.
    {
        return None;
    }
    scratch.labels.resize(n, f64::INFINITY);
    scratch.labels.fill(f64::INFINITY);
    scratch.parent.resize(n, usize::MAX);
    scratch.heap.clear();
    scratch.labels[start] = costs[start];
    scratch.heap.push(Reverse((costs[start].to_bits(), start)));
    scratch.work = (0, 1, 0, 1);
    while let Some(Reverse((bits, u))) = scratch.heap.pop() {
        scratch.work.2 += 1;
        if bits != scratch.labels[u].to_bits() {
            continue;
        }
        scratch.work.0 += 1;
        if u == goal {
            let mut p = vec![u];
            while *p.last()? != start {
                p.push(scratch.parent[*p.last()?]);
            }
            p.reverse();
            return Some((f64::from_bits(bits), p));
        }
        for &v in &adjacency[u] {
            if v >= n || forbidden[v] || !costs[v].is_finite() || costs[v] < 0. {
                continue;
            }
            let t = f64::from_bits(bits) + costs[v];
            if t < scratch.labels[v] {
                scratch.labels[v] = t;
                scratch.parent[v] = u;
                scratch.heap.push(Reverse((t.to_bits(), v)));
                scratch.work.1 += 1;
                scratch.work.3 = scratch.work.3.max(scratch.heap.len());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adaptive_route_turn_policy_and_physical_disconnection() {
        // Each vertex is a directed link. A revisit restriction on link 1 can
        // eliminate the only route that the turn graph itself permits.
        let graph = vec![vec![1], vec![2], vec![], vec![]];
        let mut search = SearchScratch::default();
        let free = vec![1.; 4];
        let mut banned = vec![false; 4];
        assert_eq!(
            frozen_suffix(&graph, &free, 0, 2, &banned, &mut search),
            Some((3., vec![0, 1, 2]))
        );
        banned[1] = true;
        assert_eq!(
            frozen_suffix(&graph, &free, 0, 2, &banned, &mut search),
            None
        );
        banned[1] = false;
        assert_eq!(
            frozen_suffix(&graph, &free, 0, 3, &banned, &mut search),
            None
        );
        assert_eq!(
            frozen_suffix(&graph, &free, 2, 2, &banned, &mut search),
            Some((1., vec![2]))
        );
    }
}
