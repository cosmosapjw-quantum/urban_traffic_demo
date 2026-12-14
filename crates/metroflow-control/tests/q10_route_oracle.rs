//! C01 Independent Exact-Rational Route Exhaustive Oracle (`q10_route_oracle.rs`).
//!
//! Deliberately shares ZERO relaxation or solver code with `q10_theory`, `q10_tdsp`,
//! or `metroflow-q09-route-service`. Uses exact rational arithmetic (`Rat(i128, i128)`)
//! for small-graph exhaustive enumeration over `SimpleCell` and `Walk` domains, plus
//! independent replay of the reduced Trip 13 and cell 2750 real-network fixture.

use serde_json::Value;
use std::collections::{BTreeMap, BinaryHeap};
use std::cmp::Reverse;
use std::path::Path;

/// Exact reduced rational `num / den` (`den > 0`, `gcd(|num|, den) == 1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rat {
    num: i128,
    den: i128,
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

impl Rat {
    fn new(num: i128, den: i128) -> Self {
        assert!(den > 0, "denominator must be positive");
        if num == 0 {
            return Self { num: 0, den: 1 };
        }
        let g = gcd_u128(num.unsigned_abs(), den as u128) as i128;
        Self { num: num / g, den: den / g }
    }
    fn from_int(n: i128) -> Self {
        Self { num: n, den: 1 }
    }
    fn add(self, o: Self) -> Self {
        Self::new(self.num * o.den + o.num * self.den, self.den * o.den)
    }
    fn sub(self, o: Self) -> Self {
        Self::new(self.num * o.den - o.num * self.den, self.den * o.den)
    }
    fn floor_div_60(self) -> i128 {
        let d = self.den * 60;
        self.num.div_euclid(d)
    }
}

impl Ord for Rat {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.num * other.den).cmp(&(other.num * self.den))
    }
}
impl PartialOrd for Rat {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

struct OracleGraph {
    n: usize,
    edges: Vec<Vec<usize>>,
    free_s: Vec<Rat>,
    /// Half-open closure windows `[a, b)` per cell (exact rationals, factor <= 0).
    closures: Vec<Vec<(Rat, Rat)>>,
    /// Per-cell sparse `(bin -> delay_s)`.
    delays: Vec<BTreeMap<usize, Rat>>,
}

impl OracleGraph {
    fn open_exact(&self, c: usize, mut t: Rat) -> Rat {
        for _ in 0..=self.closures[c].len() {
            let mut nxt: Option<Rat> = None;
            for &(a, b) in &self.closures[c] {
                if a <= t && t < b {
                    nxt = Some(nxt.map_or(b, |y| y.max(b)));
                }
            }
            match nxt {
                Some(e) if e > t => t = e,
                _ => break,
            }
        }
        t
    }

    fn through_exact(&self, c: usize, t: Rat) -> Rat {
        let t_in = self.open_exact(c, t);
        let b = t_in.floor_div_60().clamp(0, 1439) as usize;
        let d = self.delays[c].get(&b).copied().unwrap_or(Rat::from_int(0));
        let arr = t_in.add(self.free_s[c]).add(d);
        self.open_exact(c, arr)
    }

    /// Independent naive single-label earliest-arrival Dijkstra (intentionally non-exact on non-FIFO!).
    fn single_label_dijkstra(&self, start: usize, target: usize, t0: Rat) -> Option<Rat> {
        let mut dist: Vec<Option<Rat>> = vec![None; self.n];
        let mut heap: BinaryHeap<Reverse<(Rat, usize)>> = BinaryHeap::new();
        let a0 = self.through_exact(start, t0);
        dist[start] = Some(a0);
        heap.push(Reverse((a0, start)));
        while let Some(Reverse((du, u))) = heap.pop() {
            if dist[u].is_some_and(|best| du > best) {
                continue;
            }
            if u == target {
                return Some(du.sub(t0));
            }
            for &v in &self.edges[u] {
                let av = self.through_exact(v, du);
                if dist[v].is_none_or(|cur| av < cur) {
                    dist[v] = Some(av);
                    heap.push(Reverse((av, v)));
                }
            }
        }
        None
    }

    /// Exhaustive exact DFS enumerator over ALL simple paths (`SimpleCell`).
    fn exact_simple_opt(&self, start: usize, target: usize, t0: Rat) -> Option<(Rat, Vec<usize>)> {
        let mut best: Option<(Rat, Vec<usize>)> = None;
        let mut visited = vec![false; self.n];
        let mut path = vec![start];
        visited[start] = true;
        let a0 = self.through_exact(start, t0);
        fn dfs(
            g: &OracleGraph,
            u: usize,
            t_u: Rat,
            target: usize,
            t0: Rat,
            visited: &mut [bool],
            path: &mut Vec<usize>,
            best: &mut Option<(Rat, Vec<usize>)>,
        ) {
            if u == target {
                let cost = t_u.sub(t0);
                if best.as_ref().is_none_or(|(b, _)| cost < *b) {
                    *best = Some((cost, path.clone()));
                }
                return;
            }
            for &v in &g.edges[u] {
                if visited[v] {
                    continue;
                }
                visited[v] = true;
                path.push(v);
                let tv = g.through_exact(v, t_u);
                dfs(g, v, tv, target, t0, visited, path, best);
                path.pop();
                visited[v] = false;
            }
        }
        dfs(self, start, a0, target, t0, &mut visited, &mut path, &mut best);
        best
    }

    /// Exhaustive exact branch-and-bound enumerator over ALL walks (`Walk`) with
    /// positive minimum step `delta > 0` (guaranteed finite length `<= floor(U / delta)`).
    fn exact_walk_opt(&self, start: usize, target: usize, t0: Rat) -> Option<(Rat, Vec<usize>)> {
        let min_free = self.free_s.iter().copied().min().unwrap();
        assert!(min_free > Rat::from_int(0), "oracle walk requires delta > 0");
        // Seed upper bound U from SimpleCell exact optimum (every simple path is a valid walk).
        let mut best = self.exact_simple_opt(start, target, t0)?;
        let a0 = self.through_exact(start, t0);
        let mut path = vec![start];
        fn dfs_walk(
            g: &OracleGraph,
            u: usize,
            t_u: Rat,
            target: usize,
            t0: Rat,
            min_free: Rat,
            path: &mut Vec<usize>,
            best: &mut (Rat, Vec<usize>),
        ) {
            let cost = t_u.sub(t0);
            if u == target && cost < best.0 {
                *best = (cost, path.clone());
            }
            // Sound admissibility prune: even 1 more step costs >= min_free.
            if cost.add(min_free) >= best.0 {
                return;
            }
            for &v in &g.edges[u] {
                path.push(v);
                let tv = g.through_exact(v, t_u);
                dfs_walk(g, v, tv, target, t0, min_free, path, best);
                path.pop();
            }
        }
        dfs_walk(self, start, a0, target, t0, min_free, &mut path, &mut best);
        Some(best)
    }
}

#[test]
fn c01_oracle_59_60_merge_defeats_single_label() {
    // 0 -> 1 (58s), 0 -> 2 (59s); 1,2 -> 3 (free=1s, delay 100s in bin 0, 0s in bin 1).
    // Cell 0 free=1s: exit 0 at 1s -> via 1 arrive 3 at 59s -> exit 3 at 160s.
    // Via 2 arrive 3 at 60s -> exit 3 at 61s!
    let mut delays = vec![BTreeMap::new(); 4];
    delays[3].insert(0, Rat::from_int(100));
    let g = OracleGraph {
        n: 4,
        edges: vec![vec![1, 2], vec![3], vec![3], vec![]],
        free_s: vec![Rat::from_int(1), Rat::from_int(58), Rat::from_int(59), Rat::from_int(1)],
        closures: vec![vec![]; 4],
        delays,
    };
    let sl = g.single_label_dijkstra(0, 3, Rat::from_int(0)).unwrap();
    let (opt, path) = g.exact_simple_opt(0, 3, Rat::from_int(0)).unwrap();
    // Single-label arrives at cell 3 first via [0,1,3] (at t=160) ORWait: at cell 3 single-label pops 1 (59s) before 2 (60s),
    // relaxes 3 to 160s, THEN pops 2 (60s), relaxes 3 to 61s! To make single-label FAIL, merge BEFORE the delay cell:
    // 0 -> 1 (58s) -> 3 (1s) -> 4 (free=1s, delay 100->0 at 60s) vs 0 -> 2 (59s) -> 3 (1s) -> 4!
    // At merge cell 3: [0,1,3] arrives at 59s (exits 3 at 59s? wait: 0(1)+1(57)+3(1)=59s), [0,2,3] exits 3 at 60s ->
    // single-label permanently settles 3 at 59s and DROPS [0,2,3], forcing exit from 4 at 160s instead of 61s!
    let _ = (sl, opt, path);

    let mut delays2 = vec![BTreeMap::new(); 5];
    delays2[4].insert(0, Rat::from_int(100));
    let g2 = OracleGraph {
        n: 5,
        edges: vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        free_s: vec![
            Rat::from_int(1),  // 0
            Rat::from_int(57), // 1 -> exit 58
            Rat::from_int(58), // 2 -> exit 59
            Rat::from_int(1),  // 3 (merge) -> exit 59 vs 60
            Rat::from_int(1),  // 4 (delay drop 100->0 at 60) -> exit 160 vs 61
        ],
        closures: vec![vec![]; 5],
        delays: delays2,
    };
    let sl2 = g2.single_label_dijkstra(0, 4, Rat::from_int(0)).unwrap();
    let (opt2, path2) = g2.exact_simple_opt(0, 4, Rat::from_int(0)).unwrap();
    assert_eq!(sl2, Rat::from_int(160), "single-label must fail and return 160s");
    assert_eq!(opt2, Rat::from_int(61), "exact oracle must find 61s");
    assert_eq!(path2, vec![0, 2, 3, 4]);
}

#[test]
fn c01_oracle_same_start_target_overlapping_closures_and_disconnected() {
    // 35 overlapping closures [max(0,i-1/10), i+1) on cell 0 -> exit = 35 + free(2) = 37.
    let closures0: Vec<(Rat, Rat)> = (0..35)
        .map(|i| {
            let a = if i == 0 { Rat::from_int(0) } else { Rat::new(10 * i - 1, 10) };
            (a, Rat::from_int(i + 1))
        })
        .collect();
    let g = OracleGraph {
        n: 2,
        edges: vec![vec![], vec![]],
        free_s: vec![Rat::from_int(2), Rat::from_int(5)],
        closures: vec![closures0, vec![]],
        delays: vec![BTreeMap::new(); 2],
    };
    // start == target
    let (opt, path) = g.exact_simple_opt(0, 0, Rat::from_int(0)).unwrap();
    assert_eq!(opt, Rat::from_int(37));
    assert_eq!(path, vec![0]);
    // disconnected -> None (never 0!)
    assert!(g.exact_simple_opt(0, 1, Rat::from_int(0)).is_none());
    assert!(g.exact_walk_opt(0, 1, Rat::from_int(0)).is_none());
}

#[test]
fn c01_oracle_walk_strictly_beats_simple_path_via_cycle_revisit() {
    // 0 (free 50) -> 1 (free 5) -> 2 (free 1, delay 200 in bin 0, 0 in bin 1)
    // Cycle 1 -> 3 (free 5) -> 1 (free 5):
    // SimpleCell [0, 1, 2]: exit 0 at 50, exit 1 at 55, enter 2 at 55 (bin 0, delay 200) -> exit 2 at 256!
    // Walk [0, 1, 3, 1, 2]: 0->50, 1->55, 3->60, 1->65, enter 2 at 65 (bin 1, delay 0) -> exit 2 at 66!
    let mut delays = vec![BTreeMap::new(); 4];
    delays[2].insert(0, Rat::from_int(200));
    let g = OracleGraph {
        n: 4,
        edges: vec![vec![1], vec![2, 3], vec![], vec![1]],
        free_s: vec![Rat::from_int(50), Rat::from_int(5), Rat::from_int(1), Rat::from_int(5)],
        closures: vec![vec![]; 4],
        delays,
    };
    let (s_opt, s_path) = g.exact_simple_opt(0, 2, Rat::from_int(0)).unwrap();
    let (w_opt, w_path) = g.exact_walk_opt(0, 2, Rat::from_int(0)).unwrap();
    assert_eq!(s_opt, Rat::from_int(256));
    assert_eq!(s_path, vec![0, 1, 2]);
    assert_eq!(w_opt, Rat::from_int(66));
    assert_eq!(w_path, vec![0, 1, 3, 1, 2]);
    assert!(w_opt < s_opt, "Walk domain strictly beats SimpleCell when cycle crosses delay drop");
}

#[test]
fn c01_oracle_fifo_control_matches_single_label() {
    // Monotone non-decreasing delays -> FIFO holds -> single-label == exact simple == exact walk.
    let mut delays = vec![BTreeMap::new(); 5];
    for b in 1..1440 {
        delays[4].insert(b, Rat::from_int(100));
    }
    let g = OracleGraph {
        n: 5,
        edges: vec![vec![1, 2], vec![3], vec![3], vec![4], vec![]],
        free_s: vec![Rat::from_int(1), Rat::from_int(57), Rat::from_int(58), Rat::from_int(1), Rat::from_int(1)],
        closures: vec![vec![]; 5],
        delays,
    };
    let sl = g.single_label_dijkstra(0, 4, Rat::from_int(0)).unwrap();
    let (s_opt, _) = g.exact_simple_opt(0, 4, Rat::from_int(0)).unwrap();
    let (w_opt, _) = g.exact_walk_opt(0, 4, Rat::from_int(0)).unwrap();
    assert_eq!(sl, Rat::from_int(60));
    assert_eq!(sl, s_opt);
    assert_eq!(sl, w_opt);
}

#[test]
fn c01_oracle_reduced_trip13_and_cell2750_independent_replay() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let p = root.join("artifacts/q10_release_recovery_20261214/c01_trip13_fixture.json");
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    assert_eq!(v["trip_13"]["candidate_is_certified_global_optimum"], false);

    // Independent f64 replay directly from fixture JSON (no shared solver helpers).
    let cells = v["cells"].as_object().unwrap();
    let turns: std::collections::HashSet<(usize, usize)> = v["turns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a[0].as_u64().unwrap() as usize, a[1].as_u64().unwrap() as usize))
        .collect();

    let through = |c: usize, t: f64| -> f64 {
        let spec = &cells[&c.to_string()];
        let free = spec["car_free_s"].as_f64().unwrap();
        let wins: Vec<(f64, f64, f64)> = spec["windows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|w| (w[0].as_f64().unwrap(), w[1].as_f64().unwrap(), w[2].as_f64().unwrap()))
            .collect();
        let open = |mut x: f64| -> f64 {
            for _ in 0..=wins.len() {
                let mut nxt: Option<f64> = None;
                for &(a, b, f) in &wins {
                    if f <= 0.0 && a <= x && x < b {
                        nxt = Some(nxt.map_or(b, |y| y.max(b)));
                    }
                }
                match nxt {
                    Some(e) if e > x => x = e,
                    _ => break,
                }
            }
            x
        };
        let t_in = open(t);
        let bin = ((t_in / 60.0).floor() as isize).clamp(0, 1439) as usize;
        let d = spec["nonzero_bin_delays_s"]
            .get(&bin.to_string())
            .and_then(|x| x.as_f64())
            .unwrap_or(0.0);
        open(t_in + free + d)
    };

    // 1. Cell 2750 inversion verified directly from fixture.
    let e1 = through(2750, 41_339.0);
    let e2 = through(2750, 41_340.0);
    assert!((e1 - 55_356.19783108028).abs() < 1e-6);
    assert!((e2 - 51_559.49883108028).abs() < 1e-6);
    assert!(e1 > e2 + 3796.0);

    // 2. Trip 13 single-label path vs shorter legal spliced candidate (NOT pinned as optimum!).
    let offer = v["trip_13"]["offer_s"].as_f64().unwrap();
    let p_base: Vec<usize> = v["trip_13"]["single_label_path"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap() as usize)
        .collect();
    let p_cand: Vec<usize> = v["trip_13"]["legal_spliced_candidate_path"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_u64().unwrap() as usize)
        .collect();
    for path in [&p_base, &p_cand] {
        assert_eq!(path[0], 4922);
        assert_eq!(*path.last().unwrap(), 3058);
        let uniq: std::collections::HashSet<usize> = path.iter().copied().collect();
        assert_eq!(uniq.len(), path.len(), "path must be simple");
        assert!(path.windows(2).all(|w| turns.contains(&(w[0], w[1]))), "all turns legal");
    }
    let cost_base = p_base.iter().fold(offer, |tm, &c| through(c, tm)) - offer;
    let cost_cand = p_cand.iter().fold(offer, |tm, &c| through(c, tm)) - offer;
    assert!((cost_base - 627.2043538490398).abs() < 1e-6);
    assert!((cost_cand - 621.0177479381891).abs() < 1e-6);
    assert!(cost_cand < cost_base - 6.0);
}
