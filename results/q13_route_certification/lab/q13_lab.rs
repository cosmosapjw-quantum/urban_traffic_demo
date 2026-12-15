//! Q13 theory lab. Dependency-free replica of the v1.5.1 route-cost arithmetic
//! (`CertifiedTdspGraph::through` / `replay_path` in crates/metroflow-control/src/q10_tdsp.rs)
//! next to exact dyadic arithmetic, used as executable evidence for the R nodes.
//! It does not link the product crate; every replicated formula names its source.
//! Build and run:  rustc --edition=2021 -O q13_lab.rs -o q13_lab && ./q13_lab r01
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

const BIN_W: f64 = 60.0;
const N_BINS: usize = 1440;

/// q10_theory.rs `bin_index_clamped`: floor(fl(t/60)) clamped to 0..=1439.
fn bin_fl(t: f64) -> usize {
    ((t / BIN_W).floor() as isize).clamp(0, (N_BINS - 1) as isize) as usize
}

// ---------- exact dyadic numbers: value = v * 2^-SH ----------
const SH: i32 = 64;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Dy(i128);
impl Dy {
    fn from_f64(x: f64) -> Dy {
        assert!(x.is_finite(), "non-finite");
        if x == 0.0 {
            return Dy(0);
        }
        let bits = x.to_bits();
        let neg = bits >> 63 == 1;
        let exp = ((bits >> 52) & 0x7ff) as i32;
        let frac = (bits & ((1u64 << 52) - 1)) as i128;
        let (m, e) = if exp == 0 { (frac, -1074) } else { (frac | (1i128 << 52), exp - 1075) };
        let s = e + SH;
        let v = if s >= 0 {
            assert!(s < 70, "too large for the lab scale");
            m << s
        } else {
            assert!(m & ((1i128 << (-s)) - 1) == 0, "finer than 2^-64");
            m >> (-s)
        };
        Dy(if neg { -v } else { v })
    }
    fn add(self, o: Dy) -> Dy {
        Dy(self.0 + o.0)
    }
    fn sub(self, o: Dy) -> Dy {
        Dy(self.0 - o.0)
    }
    fn bin(self) -> usize {
        let unit: i128 = 60i128 << SH;
        self.0.div_euclid(unit).clamp(0, (N_BINS - 1) as i128) as usize
    }
    /// Exact decimal string with `digits` fractional digits (truncated).
    fn dec(self, digits: usize) -> String {
        let neg = self.0 < 0;
        let a = self.0.unsigned_abs();
        let ip = a >> SH;
        let mut fr = a & ((1u128 << SH) - 1);
        let mut s = format!("{}{}.", if neg { "-" } else { "" }, ip);
        for _ in 0..digits {
            fr *= 10;
            s.push(char::from(b'0' + (fr >> SH) as u8));
            fr &= (1u128 << SH) - 1;
        }
        s
    }
}

// ---------- graph replica ----------
struct G {
    succ: Vec<Vec<usize>>,
    free: Vec<f64>,
    delay: Vec<BTreeMap<usize, f64>>,
    /// merged, sorted, disjoint closure intervals [a, b) per cell
    clo: Vec<Vec<(f64, f64)>>,
}
impl G {
    fn new(n: usize) -> G {
        G { succ: vec![vec![]; n], free: vec![1.0; n], delay: vec![BTreeMap::new(); n], clo: vec![vec![]; n] }
    }
    fn n(&self) -> usize {
        self.free.len()
    }
    fn d(&self, c: usize, b: usize) -> f64 {
        *self.delay[c].get(&b).unwrap_or(&0.0)
    }
    /// q10_tdsp.rs `open_exact`
    fn open_fl(&self, c: usize, t: f64) -> f64 {
        if !t.is_finite() {
            return t;
        }
        for &(a, b) in &self.clo[c] {
            if a <= t && t < b {
                return b;
            }
        }
        t
    }
    /// q10_tdsp.rs `through_from_tin`: open(t_in + free + delay(bin(t_in))), left to right.
    fn tft_fl(&self, c: usize, t_in: f64) -> f64 {
        let a = t_in + self.free[c] + self.d(c, bin_fl(t_in));
        self.open_fl(c, a)
    }
    fn through_fl(&self, c: usize, t: f64) -> f64 {
        let t_in = self.open_fl(c, t);
        self.tft_fl(c, t_in)
    }
    /// q10_tdsp.rs `replay_path` arithmetic (without the path checks).
    fn replay_fl(&self, p: &[usize], t0: f64) -> f64 {
        let mut t = t0;
        for &c in p {
            t = self.through_fl(c, t);
        }
        (t - t0).max(0.0)
    }
    fn open_ex(&self, c: usize, t: Dy) -> Dy {
        for &(a, b) in &self.clo[c] {
            if Dy::from_f64(a) <= t && t < Dy::from_f64(b) {
                return Dy::from_f64(b);
            }
        }
        t
    }
    fn through_ex(&self, c: usize, t: Dy) -> Dy {
        let t_in = self.open_ex(c, t);
        let a = t_in.add(Dy::from_f64(self.free[c])).add(Dy::from_f64(self.d(c, t_in.bin())));
        self.open_ex(c, a)
    }
    fn replay_ex(&self, p: &[usize], t0: f64) -> Dy {
        let mut t = Dy::from_f64(t0);
        for &c in p {
            t = self.through_ex(c, t);
        }
        t.sub(Dy::from_f64(t0))
    }
    /// q10_tdsp.rs `reverse_h_free_with_next`: reverse Dijkstra on free times, keyed by f64 bits.
    fn h_free(&self, target: usize) -> Vec<f64> {
        let n = self.n();
        let mut rev = vec![vec![]; n];
        for u in 0..n {
            for &v in &self.succ[u] {
                rev[v].push(u);
            }
        }
        let mut h = vec![f64::INFINITY; n];
        let mut hp = BinaryHeap::new();
        h[target] = 0.0;
        hp.push(Reverse((0.0f64.to_bits(), target)));
        while let Some(Reverse((bits, v))) = hp.pop() {
            let dv = f64::from_bits(bits);
            if dv > h[v] {
                continue;
            }
            let step = self.free[v] + dv;
            for &u in &rev[v] {
                if step < h[u] {
                    h[u] = step;
                    hp.push(Reverse((step.to_bits(), u)));
                }
            }
        }
        h
    }
    /// q10_tdsp.rs FIFO test + suffix-minimum envelope rows (from_expost).
    fn env_row(&self, c: usize) -> Option<Vec<f64>> {
        if self.delay[c].is_empty() {
            return None;
        }
        let mut non_fifo = false;
        for b in 1..N_BINS {
            if self.d(c, b - 1) > self.d(c, b) {
                let tb = b as f64 * BIN_W;
                let tl = f64::from_bits(tb.to_bits() - 1);
                if self.tft_fl(c, tl) > self.tft_fl(c, tb) {
                    non_fifo = true;
                    break;
                }
            }
        }
        if !non_fifo {
            return None;
        }
        let mut suf = vec![f64::INFINITY; N_BINS];
        let mut run = f64::INFINITY;
        for b in (0..N_BINS).rev() {
            let v = self.tft_fl(c, b as f64 * BIN_W);
            if v < run {
                run = v;
            }
            suf[b] = run;
        }
        Some(suf)
    }
    /// q10_tdsp.rs `through_env` (v1.5.1).
    fn through_env_v151(&self, c: usize, t: f64, env: &Option<Vec<f64>>) -> f64 {
        let t_in = self.open_fl(c, t);
        let cur = self.tft_fl(c, t_in);
        let suf = match env {
            None => return cur,
            Some(s) => s,
        };
        let b_lo = bin_fl(t_in);
        let b_hi = bin_fl(next_up_nonneg(t_in));
        let mut lb = cur;
        if b_lo + 1 < N_BINS {
            lb = lb.min(suf[b_lo + 1]);
        }
        if b_hi < N_BINS && b_hi > b_lo {
            lb = lb.min(suf[b_hi]);
        }
        next_down_pos(lb)
    }
}

fn next_down_pos(x: f64) -> f64 {
    if x.is_finite() && x > 0.0 { f64::from_bits(x.to_bits() - 1) } else { x }
}
fn next_up_nonneg(x: f64) -> f64 {
    if x.is_finite() && x >= 0.0 { f64::from_bits(x.to_bits() + 1) } else { x }
}
fn ulp_at(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1) - x
}

/// The frozen witness of docs/qim/q13_route_certification_20261215/metroflow_boundary.rs.
fn witness() -> (G, f64, usize) {
    let target = 107usize;
    let mut g = G::new(108);
    g.succ[0] = vec![1, 2];
    g.succ[1] = vec![3];
    g.succ[2] = vec![3];
    g.succ[3] = vec![4, 5];
    g.succ[4] = vec![6];
    g.succ[5] = vec![6];
    for i in 6..target {
        g.succ[i] = vec![i + 1];
    }
    let mut free = vec![1.0, 1.0, 2.0, 1.0, 1.0, 2.0];
    free.extend([0.1; 100]);
    free.extend([59.5, 1.0]);
    g.free = free;
    let penalty = 2.0 + 6.0 * (39600.0f64.next_up() - 39600.0);
    g.delay[106].insert(658, penalty);
    g.delay[107].insert(660, 54.0);
    (g, f64::from_bits(4675665019499708430), target)
}
fn witness_path(a: usize, b: usize) -> Vec<usize> {
    let mut p = vec![0, a, 3, b];
    p.extend(6..=107);
    p
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn unif(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

fn r01() {
    println!("R01 cost definition checks");
    // 1. witness replica vs the B01 product output (strings printed by the product test)
    let (g, t0, _) = witness();
    let expected = [
        ((1, 4), "39600.00000000000000000", "130.49999999989813659"),
        ((1, 5), "39601.00000000000000000", "131.49999999989813659"),
        ((2, 4), "39601.00000000000000000", "131.49999999989813659"),
        ((2, 5), "39599.99999999995634425", "76.49999999985448085"),
    ];
    let mut all_match = true;
    for ((a, b), e_entry, e_cost) in expected {
        let p = witness_path(a, b);
        let mut t = t0;
        for &c in &p[..p.len() - 1] {
            t = g.through_fl(c, t);
        }
        let entry = t;
        let cost = g.replay_fl(&p, t0);
        let m = format!("{entry:.17}") == e_entry && format!("{cost:.17}") == e_cost;
        all_match &= m;
        let ex = g.replay_ex(&p, t0);
        let mut te = Dy::from_f64(t0);
        for &c in &p[..p.len() - 1] {
            te = g.through_ex(c, te);
        }
        println!(
            "witness ({a},{b}) fl_entry={entry:.17} bin={} fl_cost={cost:.17} bits={} matches_product={m} | exact_entry={} bin={} exact_cost={}",
            bin_fl(entry), cost.to_bits(), te.dec(20), te.bin(), ex.dec(20)
        );
    }
    println!("witness_replica_matches_product_bits={all_match}");
    // 2. bin index exactness at every boundary and on random times
    let mut bad = 0;
    for k in 1..=2000u32 {
        let tb = 60.0 * k as f64;
        let tl = f64::from_bits(tb.to_bits() - 1);
        for &t in &[tb, tl] {
            if bin_fl(t) != Dy::from_f64(t).bin() {
                bad += 1;
            }
        }
    }
    let mut r = Rng(0x9e3779b97f4a7c15);
    let mut bad_rand = 0;
    let n_rand = 2_000_000;
    for _ in 0..n_rand {
        let t = r.unif() * 200_000.0;
        if bin_fl(t) != Dy::from_f64(t).bin() {
            bad_rand += 1;
        }
    }
    println!("bin_exactness boundary_points=4000 mismatches={bad} random_points={n_rand} mismatches={bad_rand}");
    // 3. ExPostGraph::through closure arithmetic t + (x - t) versus open_exact's x
    let mut r = Rng(0x243f6a8885a308d3);
    let mut diff = 0;
    let mut shown = 0;
    let n_cl = 2_000_000;
    for _ in 0..n_cl {
        let x = (r.unif() * 86_400.0).max(1.0);
        let t = r.unif() * x;
        if t >= x {
            continue;
        }
        let alt = t + (x - t);
        if alt != x {
            diff += 1;
            if shown < 3 {
                shown += 1;
                println!(
                    "closure_formula_example t={t:e} (bits {}) closure_end={x:.17} t+(x-t)={alt:.17} ulps_off={}",
                    t.to_bits(), (alt.to_bits() as i64 - x.to_bits() as i64)
                );
            }
        }
    }
    println!("closure_formula_divergence samples={n_cl} differing={diff}");
    // 4. edge cases of the replay arithmetic
    println!("edge nan_minus_t0_max0={} inf_minus_inf_max0={} (replay_path returns this as cost)", (f64::NAN - 1.0).max(0.0), (f64::INFINITY - f64::INFINITY).max(0.0));
    let mut g2 = G::new(2);
    g2.succ[0] = vec![1];
    g2.free = vec![2.0, 3.0];
    println!("edge start_eq_target cost={} (through(start,t0)-t0, positive)", g2.replay_fl(&[0], 100.0));
    g2.delay[1].insert(1439, 5.0);
    println!("edge post_horizon bin(90000)={} delay_used={} cost={}", bin_fl(90000.0), g2.d(1, bin_fl(90000.0)), g2.replay_fl(&[0, 1], 89990.0));
    let mut g3 = G::new(1);
    g3.free = vec![1.0];
    g3.clo[0] = vec![(10.0, 30.0)]; // merged form of [10,20) and [20,30)
    println!("edge adjacent_closures_merged entry_at_15 exit={}", g3.through_fl(0, 15.0));
}

fn r02() {
    println!("R02 boundary and accumulated error");
    let (g, t0, target) = witness();
    let u_ulp = ulp_at(39600.0f64.next_down());
    println!("ulp_below_39600={u_ulp:e} (2^-37={:e})", 2f64.powi(-37));
    // forward trace of the optimal path (2,5) and of (1,4)
    for (a, b) in [(2usize, 5usize), (1, 4)] {
        let p = witness_path(a, b);
        let mut t = t0;
        let mut te = Dy::from_f64(t0);
        let mut drift_at_106 = String::new();
        for (i, &c) in p.iter().enumerate() {
            if c == 106 {
                drift_at_106 = format!(
                    "entry106_fl={t:.17} exact={} bin_fl={} bin_ex={} fl_minus_exact_ulps={:.3}",
                    te.dec(17), bin_fl(t), te.bin(),
                    (Dy::from_f64(t).sub(te)).0 as f64 / (Dy::from_f64(u_ulp)).0 as f64
                );
            }
            t = g.through_fl(c, t);
            te = g.through_ex(c, te);
            let _ = i;
        }
        println!("path ({a},{b}) {drift_at_106}");
    }
    // v1.5.1 admissible_f on every prefix of the optimal path (2,5)
    let h = g.h_free(target);
    let env = g.env_row(target);
    let tgt_free = g.free[target];
    let u_inc = 130.49999999989814f64; // incumbent returned by v1.5.1
    let p = witness_path(2, 5);
    let mut t = t0;
    let mut first_pruned = None;
    for (k, &u) in p.iter().enumerate() {
        t = g.through_fl(u, t); // exit time of u
        if u == target {
            break;
        }
        let gcost = (t - t0).max(0.0);
        let f_free = next_down_pos(gcost + h[u]);
        let pre = (h[u] - tgt_free).max(0.0);
        let t_in_lb = next_down_pos(t + pre);
        let exit_lb = g.through_env_v151(target, t_in_lb, &env);
        let f_tgt = next_down_pos((exit_lb - t0).max(0.0));
        let f = f_free.max(f_tgt);
        if first_pruned.is_none() && f >= u_inc {
            first_pruned = Some(k);
        }
        if k < 6 || u == 105 || u == 106 || (f >= u_inc && first_pruned == Some(k)) {
            println!(
                "prefix k={k} cell={u} exit={t:.17} f_free={f_free:.11} t_in_lb={t_in_lb:.17} bin={} f_tgt={f_tgt:.11} pruned_vs_U={}",
                bin_fl(t_in_lb), f >= u_inc
            );
        }
    }
    println!("first_pruned_prefix_index={first_pruned:?} (cell {:?})", first_pruned.map(|k| p[k]));
    // true target entry versus the bound computed at cell 5
    let mut t5 = t0;
    for &c in &p[..4] {
        t5 = g.through_fl(c, t5);
    }
    let lb = t5 + (h[5] - tgt_free);
    let mut entry = t0;
    for &c in &p[..p.len() - 1] {
        entry = g.through_fl(c, entry);
    }
    println!(
        "at_cell5 t_u={t5:.17} pre_tgt={:.17} t_u+pre={lb:.17} next_down={:.17} true_entry={entry:.17} gap_ulps={}",
        h[5] - tgt_free, next_down_pos(lb), lb.to_bits() as i64 - entry.to_bits() as i64
    );
    // 59 -> 60 inversion: 600 sequential additions of 0.1 from t=0 (no inversion: both bin 1)
    let mut s = 0.0f64;
    let mut se = Dy(0);
    for _ in 0..600 {
        s += 0.1;
        se = se.add(Dy::from_f64(0.1));
    }
    println!("no_inversion_600x0.1 fl_sum={s:.17} bin_fl={} exact_sum={} bin_ex={}", bin_fl(s), se.dec(20), se.bin());
    // search both inversion directions at the 60 s boundary: start near 60 - k f, k sequential additions of f
    let mut found_down = None;
    let mut found_up = None;
    'outer: for &f in &[0.1f64, 0.2, 0.3, 0.7, 1.1, 0.35] {
        for k in 2..=60usize {
            let base = 60.0 - k as f64 * f;
            if base <= 0.0 {
                continue;
            }
            for j in -64i64..=64 {
                let t0s = f64::from_bits((base.to_bits() as i64 + j) as u64);
                let mut s = t0s;
                let mut se = Dy::from_f64(t0s);
                for _ in 0..k {
                    s += f;
                    se = se.add(Dy::from_f64(f));
                }
                if bin_fl(s) < se.bin() && found_down.is_none() {
                    found_down = Some((f, k, t0s, s, se));
                }
                if bin_fl(s) > se.bin() && found_up.is_none() {
                    found_up = Some((f, k, t0s, s, se));
                }
                if found_down.is_some() && found_up.is_some() {
                    break 'outer;
                }
            }
        }
    }
    for (name, v) in [("fl_below_exact_above", found_down), ("fl_above_exact_below", found_up)] {
        match v {
            Some((f, k, t0s, s, se)) => println!(
                "inversion_59_60 {name} free={f} k={k} start={t0s:.17} start_bits={} fl_end={s:.17} bin_fl={} exact_end={} bin_ex={}",
                t0s.to_bits(), bin_fl(s), se.dec(20), se.bin()
            ),
            None => println!("inversion_59_60 {name} none_found"),
        }
    }
    // 100 -> 0 -> 100: interior minimum that an endpoint-only rule misses
    let mut g4 = G::new(1);
    g4.free = vec![1.0];
    g4.delay[0].insert(9, 100.0);
    g4.delay[0].insert(11, 100.0);
    let a_x = g4.tft_fl(0, 550.0); // query in bin 9
    let interior = g4.tft_fl(0, 600.0); // first value of bin 10
    let end_only = a_x.min(g4.tft_fl(0, 660.0)); // query point and the next-bin endpoint only
    let mut suffix = f64::INFINITY;
    for b in 10..N_BINS {
        suffix = suffix.min(g4.tft_fl(0, b as f64 * BIN_W));
    }
    let true_env = a_x.min(suffix);
    println!("delay_100_0_100 A(550)={a_x} A(600)={interior} endpoint_only_bound={end_only} suffix_min_bound={true_env} endpoint_rule_misses={}", end_only > true_env);
}

// ---------- random adversarial instances (shared by R03-R06) ----------
struct Inst {
    g: G,
    t0: f64,
    target: usize,
}

/// Random small graph whose arrivals cluster near a 60 s boundary `60*B`.
fn random_inst(r: &mut Rng) -> Inst {
    let n = 6 + (r.next() % 7) as usize; // 6..12 cells
    let target = n - 1;
    let mut g = G::new(n);
    let palette = [0.1f64, 0.3, 0.7, 1.0, 2.0, 0.2, 1.1, 0.35];
    for c in 0..n {
        g.free[c] = if r.next() % 3 == 0 { 0.05 + r.unif() * 4.0 } else { palette[(r.next() % palette.len() as u64) as usize] };
    }
    // forward chain plus random extra edges (some backward, giving cycles for Walk)
    for c in 0..n - 1 {
        g.succ[c].push(c + 1);
        for _ in 0..2 {
            let v = (r.next() % n as u64) as usize;
            if v != c && !g.succ[c].contains(&v) && (v > c || r.next() % 4 == 0) {
                g.succ[c].push(v);
            }
        }
        g.succ[c].sort_unstable();
    }
    let b = 100 + (r.next() % 1200) as usize;
    let mean_path: f64 = g.free.iter().sum::<f64>() * 0.6;
    let base = 60.0 * b as f64 - mean_path;
    let j = (r.next() % 400) as i64 - 200;
    let t0 = f64::from_bits((base.to_bits() as i64 + j) as u64).max(0.0);
    // non-FIFO delay drops around the boundary on a few cells, sometimes on the target
    for _ in 0..(1 + r.next() % 3) {
        let c = (r.next() % n as u64) as usize;
        let k = b - 1 + (r.next() % 3) as usize;
        let big = [54.0, 100.0, 2.0 + 6.0 * 2f64.powi(-37), 5.0, 0.5][(r.next() % 5) as usize];
        g.delay[c].insert(k, big);
        if r.next() % 2 == 0 {
            g.delay[c].insert(k + 2, big * 0.5);
        }
    }
    if r.next() % 4 == 0 {
        let c = (r.next() % n as u64) as usize;
        let a = 60.0 * b as f64 - 3.0 + r.unif() * 4.0;
        g.clo[c] = vec![(a, a + 0.5 + r.unif() * 3.0)];
    }
    Inst { g, t0, target }
}

/// All simple paths start->target (cap), with the exit time after every prefix.
fn enum_simple(inst: &Inst, cap: usize) -> Vec<(Vec<usize>, Vec<f64>)> {
    let mut out = Vec::new();
    let mut path = vec![0usize];
    let mut times = vec![inst.g.through_fl(0, inst.t0)];
    fn dfs(inst: &Inst, path: &mut Vec<usize>, times: &mut Vec<f64>, out: &mut Vec<(Vec<usize>, Vec<f64>)>, cap: usize) {
        if out.len() >= cap {
            return;
        }
        let u = *path.last().unwrap();
        if u == inst.target {
            out.push((path.clone(), times.clone()));
            return;
        }
        for &v in &inst.g.succ[u] {
            if path.contains(&v) {
                continue;
            }
            let t = inst.g.through_fl(v, *times.last().unwrap());
            path.push(v);
            times.push(t);
            dfs(inst, path, times, out, cap);
            path.pop();
            times.pop();
        }
    }
    dfs(inst, &mut path, &mut times, &mut out, cap);
    out
}

/// Exact reverse shortest sums of w(c)=max(free_c - delta, 0) over cells strictly between u and target,
/// with each weight rounded down to the 2^-64 grid (a smaller weight keeps the bound valid).
fn pre_lo_exact(g: &G, target: usize, delta: f64) -> Vec<Option<Dy>> {
    let n = g.n();
    let w: Vec<Dy> = (0..n)
        .map(|c| {
            let x = Dy::from_f64(g.free[c]).sub(Dy::from_f64(delta));
            if x.0 < 0 { Dy(0) } else { x }
        })
        .collect();
    // dist[v] = min over paths v..target of sum of w over cells from v (inclusive) to target (exclusive)
    let mut dist: Vec<Option<Dy>> = vec![None; n];
    dist[target] = Some(Dy(0));
    // Bellman-Ford style relaxation (small graphs; weights >= 0)
    for _ in 0..n {
        for v in 0..n {
            if v == target {
                continue;
            }
            for &s in &g.succ[v] {
                if let Some(ds) = dist[s] {
                    let cand = w[v].add(ds);
                    if dist[v].map_or(true, |d| cand < d) {
                        dist[v] = Some(cand);
                    }
                }
            }
        }
    }
    (0..n)
        .map(|u| g.succ[u].iter().filter_map(|&v| dist[v]).min())
        .collect()
}

/// Largest f64 not above the exact dyadic value.
fn dy_floor_f64(x: Dy) -> f64 {
    let approx = x.0 as f64 / 2f64.powi(SH);
    let mut f = approx;
    while Dy::from_f64(f) > x {
        f = f.next_down();
    }
    while Dy::from_f64(f.next_up()) <= x {
        f = f.next_up();
    }
    f
}

/// Suffix minima of A_c at bin starts: suf[b] = min_{b' >= b} A_c(60 b'), suf[N_BINS] = inf.
fn suffix_starts(g: &G, c: usize) -> Vec<f64> {
    let mut suf = vec![f64::INFINITY; N_BINS + 1];
    for b in (0..N_BINS).rev() {
        suf[b] = suf[b + 1].min(g.tft_fl(c, b as f64 * BIN_W));
    }
    suf
}

/// R04 suffix-minimum envelope E_c(x) = min{A_c(y): y >= x}, evaluated at open(x) and all later bin starts.
fn env_exact_suffix(g: &G, c: usize, x: f64, suf: &[f64]) -> f64 {
    let tau = g.open_fl(c, x);
    g.tft_fl(c, tau).min(suf[bin_fl(tau) + 1])
}

struct BoundStats {
    checks: u64,
    viol_g: u64,
    viol_v151_free: u64,
    viol_v151_tgt: u64,
    viol_r04: u64,
    stagnations: u64,
}

fn check_bounds(inst: &Inst, stats: &mut BoundStats, example: &mut Option<String>) {
    let paths = enum_simple(inst, 4000);
    if paths.is_empty() {
        return;
    }
    let g = &inst.g;
    let t0 = inst.t0;
    let tmax = paths.iter().map(|(_, ts)| *ts.last().unwrap()).fold(0.0f64, f64::max);
    let delta = ulp_at(2.0 * tmax.max(1.0)); // >= ulp(x)/2 for every exact sum x <= 2*tmax
    let h = g.h_free(inst.target);
    let env = g.env_row(inst.target);
    let pre_lo = pre_lo_exact(g, inst.target, delta);
    let suf = suffix_starts(g, inst.target);
    let tgt_free = g.free[inst.target];
    for (p, ts) in &paths {
        let cost = (ts.last().unwrap() - t0).max(0.0);
        for k in 0..p.len() {
            let u = p[k];
            let tu = ts[k];
            stats.checks += 1;
            let gc = (tu - t0).max(0.0);
            if gc > cost {
                stats.viol_g += 1;
            }
            if k > 0 && ts[k] == ts[k - 1] {
                stats.stagnations += 1;
            }
            if u == inst.target {
                continue;
            }
            // v1.5.1 terms
            let f_free = next_down_pos(gc + h[u]);
            let pre = (h[u] - tgt_free).max(0.0);
            let t_in_lb = next_down_pos(tu + pre);
            let f_tgt = next_down_pos((g.through_env_v151(inst.target, t_in_lb, &env) - t0).max(0.0));
            if f_free > cost {
                stats.viol_v151_free += 1;
            }
            if f_tgt > cost {
                stats.viol_v151_tgt += 1;
                if example.is_none() {
                    *example = Some(format!(
                        "t0={:.17} path={:?} prefix_cell={u} f_tgt={f_tgt:.17} completion_cost={cost:.17}",
                        t0, p
                    ));
                }
            }
            // R04 safe forward bound
            if let Some(pl) = pre_lo[u] {
                let entry_lo = dy_floor_f64(Dy::from_f64(tu).add(pl));
                let e = env_exact_suffix(g, inst.target, entry_lo, &suf);
                let f_r04 = gc.max((e - t0).max(0.0));
                if f_r04 > cost {
                    stats.viol_r04 += 1;
                }
            }
        }
    }
}

fn r03_r04(mode: &str) {
    let n_inst: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(3000);
    let mut r = Rng(0x5851f42d4c957f2d);
    let mut st = BoundStats { checks: 0, viol_g: 0, viol_v151_free: 0, viol_v151_tgt: 0, viol_r04: 0, stagnations: 0 };
    let mut ex = None;
    // the witness first
    let (wg, wt0, wtarget) = witness();
    let w = Inst { g: wg, t0: wt0, target: wtarget };
    check_bounds(&w, &mut st, &mut ex);
    println!(
        "{mode} witness: checks={} viol_g={} viol_v151_f_free={} viol_v151_f_tgt={} viol_r04={}",
        st.checks, st.viol_g, st.viol_v151_free, st.viol_v151_tgt, st.viol_r04
    );
    for _ in 0..n_inst {
        let inst = random_inst(&mut r);
        check_bounds(&inst, &mut st, &mut ex);
    }
    println!(
        "{mode} random instances={n_inst} prefix_checks={} viol_g={} viol_v151_f_free={} viol_v151_f_tgt={} viol_r04={} zero_progress_steps={}",
        st.checks, st.viol_g, st.viol_v151_free, st.viol_v151_tgt, st.viol_r04, st.stagnations
    );
    if let Some(e) = ex {
        println!("{mode} first_v151_f_tgt_violation {e}");
    }
    if mode == "r04" {
        r04_extra();
    }
    if mode == "r03" {
        // stagnation: a positive free time below half an ulp leaves the time unchanged
        let t = 100_000.0f64;
        let f = ulp_at(t) * 0.25;
        println!("r03 stagnation t={t} free={f:e} fl(t+free)==t: {}", t + f == t);
        // later label at the same cell can finish earlier (non-FIFO): witness cell 106
        let (g, t0, _) = witness();
        for (a, b) in [(1usize, 4usize), (2, 5)] {
            let p = witness_path(a, b);
            let mut t = t0;
            let mut entry106 = 0.0;
            for &c in &p {
                if c == 106 {
                    entry106 = t;
                }
                t = g.through_fl(c, t);
            }
            println!("r03 label_at_cell106 path=({a},{b}) entry={entry106:.17} final_exit={t:.17}");
        }
        // overflow: finite inputs can overflow to infinity; the bound then equals the (infinite) replay
        let big = f64::MAX;
        println!("r03 overflow fl(MAX+MAX)={} (rejected as non-finite by the contract)", big + big);
    }
}

/// R04 property checks: monotonicity of A_c inside a bin, monotonicity and validity of E_c,
/// the per-step slack inequality, and the bound along the witness optimum.
fn r04_extra() {
    let mut r = Rng(0x2545f4914f6cdd1d);
    let (mut mono_pairs, mut mono_bad) = (0u64, 0u64);
    let (mut env_pairs, mut env_bad, mut env_valid, mut env_valid_bad) = (0u64, 0u64, 0u64, 0u64);
    let (mut slack_n, mut slack_bad, mut slack_needed) = (0u64, 0u64, 0u64);
    for _ in 0..2000 {
        let inst = random_inst(&mut r);
        let g = &inst.g;
        for c in 0..g.n() {
            let suf = suffix_starts(g, c);
            for _ in 0..200 {
                // two entry times in the same bin, including adjacent representable values
                let b = bin_fl(inst.t0) + (r.next() % 4) as usize;
                let lo = b as f64 * BIN_W;
                let x1 = lo + r.unif() * 59.999;
                let x2 = if r.next() % 3 == 0 { x1.next_up() } else { x1 + r.unif() * (lo + 60.0 - x1) };
                if bin_fl(x2) == bin_fl(x1) && x2 >= x1 {
                    mono_pairs += 1;
                    if g.tft_fl(c, x1) > g.tft_fl(c, x2) {
                        mono_bad += 1;
                    }
                }
                // E monotone and E(x) <= A(y) for y >= x
                let ya = inst.t0 + r.unif() * 200.0;
                let yb = ya + r.unif() * 120.0;
                env_pairs += 1;
                if env_exact_suffix(g, c, ya, &suf) > env_exact_suffix(g, c, yb, &suf) {
                    env_bad += 1;
                }
                env_valid += 1;
                if env_exact_suffix(g, c, ya, &suf) > g.through_fl(c, yb) {
                    env_valid_bad += 1;
                }
            }
        }
        // per-step slack: fl(t + f) >= t + f - delta with delta = ulp(2T), T bounding the exact sum
        for _ in 0..500 {
            let t = inst.t0 + r.unif() * 500.0;
            let f = g.free[(r.next() % g.n() as u64) as usize];
            let tmax = t + f;
            let delta = ulp_at(2.0 * tmax);
            let exact = Dy::from_f64(t).add(Dy::from_f64(f));
            let fl = Dy::from_f64(t + f);
            slack_n += 1;
            if fl < exact {
                slack_needed += 1;
            }
            if fl < exact.sub(Dy::from_f64(delta)) {
                slack_bad += 1;
            }
        }
    }
    println!("r04 within_bin_monotone pairs={mono_pairs} decreasing={mono_bad}");
    println!("r04 envelope_monotone pairs={env_pairs} decreasing={env_bad}; envelope_below_A pairs={env_valid} above={env_valid_bad}");
    println!("r04 step_slack samples={slack_n} rounded_down={slack_needed} beyond_delta={slack_bad}");
    // bound along the witness optimum
    let (g, t0, target) = witness();
    let p = witness_path(2, 5);
    let mut tmax = t0;
    {
        let mut t = t0;
        for &c in &p {
            t = g.through_fl(c, t);
            tmax = tmax.max(t);
        }
    }
    let delta = ulp_at(2.0 * tmax);
    let pre_lo = pre_lo_exact(&g, target, delta);
    let suf = suffix_starts(&g, target);
    let env = g.env_row(target);
    let h = g.h_free(target);
    let mut t = t0;
    for (k, &u) in p.iter().enumerate() {
        t = g.through_fl(u, t);
        if u == target {
            println!("r04 witness_optimum cost={:.17}", (t - t0).max(0.0));
            break;
        }
        if k < 5 || u == 105 || u == 106 {
            let gc = (t - t0).max(0.0);
            let entry_lo = dy_floor_f64(Dy::from_f64(t).add(pre_lo[u].unwrap()));
            let f_r04 = gc.max((env_exact_suffix(&g, target, entry_lo, &suf) - t0).max(0.0));
            let pre = (h[u] - g.free[target]).max(0.0);
            let f_v151 = next_down_pos((g.through_env_v151(target, next_down_pos(t + pre), &env) - t0).max(0.0));
            println!("r04 witness prefix cell={u} entry_lo={entry_lo:.17} bin={} f_r04={f_r04:.17} v151_f_tgt={f_v151:.17}", bin_fl(entry_lo));
        }
    }
    println!("r04 delta_used={delta:e} (ulp(2*Tmax), Tmax={tmax:.6})");
}

// ---------- R05: backward pruning and the other pruning premises ----------
const NEG: f64 = f64::NEG_INFINITY;

/// q10_tdsp.rs `backward_latest_entry` (v1.5.1).
fn ble_v151(g: &G, w: usize, t_cap: f64, t_min: f64) -> f64 {
    if !t_cap.is_finite() {
        return f64::INFINITY;
    }
    let free = g.free[w];
    let max_possible = t_cap - free;
    let t_in_min = g.open_fl(w, t_min);
    if max_possible < t_in_min {
        return NEG;
    }
    let b_top = bin_fl(max_possible);
    let b_min = bin_fl(t_in_min);
    if g.delay[w].is_empty() {
        if g.tft_fl(w, t_in_min) > t_cap {
            return NEG;
        }
        return next_up_nonneg(next_up_nonneg(max_possible));
    }
    let mut b = b_top;
    loop {
        let probe = (b as f64 * BIN_W).max(t_in_min);
        if g.tft_fl(w, probe) <= t_cap {
            let raw_hi = t_cap - free - g.d(w, b);
            let bin_upper = if b + 1 < N_BINS { (b + 1) as f64 * BIN_W } else { f64::INFINITY };
            let hi = raw_hi.min(bin_upper);
            if hi >= t_in_min {
                return next_up_nonneg(next_up_nonneg(hi));
            }
        }
        if b == b_min {
            break;
        }
        b -= 1;
    }
    NEG
}

/// Exact supremum of feasible entry times: the largest representable t_in >= open(t_min)
/// with A0_w(t_in) <= t_cap, found per bin by bisection on the (monotone) bit pattern.
fn sup_entry_exact(g: &G, w: usize, t_cap: f64, t_min: f64) -> f64 {
    let t_in_min = g.open_fl(w, t_min);
    if !t_cap.is_finite() || t_cap < t_in_min {
        return NEG;
    }
    let b_top = bin_fl(t_cap);
    let b_min = bin_fl(t_in_min);
    let mut b = b_top;
    loop {
        let lo = (b as f64 * BIN_W).max(t_in_min);
        let hi_ex = if b + 1 < N_BINS { (b + 1) as f64 * BIN_W } else { t_cap.next_up() };
        if lo < hi_ex && g.tft_fl(w, lo) <= t_cap {
            let (mut a, mut z) = (lo.to_bits(), hi_ex.next_down().to_bits());
            while a < z {
                let m = a + (z - a + 1) / 2;
                if g.tft_fl(w, f64::from_bits(m)) <= t_cap { a = m } else { z = m - 1 }
            }
            return f64::from_bits(a);
        }
        if b == b_min {
            break;
        }
        b -= 1;
    }
    NEG
}

/// Largest T with fl(T - t0) <= u (bisection on bits; the predicate is monotone in T).
fn cap_exact(t0: f64, u: f64) -> f64 {
    let (mut a, mut z) = (t0.to_bits(), (4.0 * (t0 + u) + 1.0).to_bits());
    while a < z {
        let m = a + (z - a + 1) / 2;
        if (f64::from_bits(m) - t0) <= u { a = m } else { z = m - 1 }
    }
    f64::from_bits(a)
}

/// q10_tdsp.rs `backward_prune` with a pluggable per-cell inverse; returns latest exit per cell.
fn bprune(g: &G, target: usize, cap_hi: f64, t_min: f64, inv: &dyn Fn(&G, usize, f64, f64) -> f64) -> Vec<f64> {
    let n = g.n();
    let mut latest = vec![NEG; n];
    let lat_tgt = inv(g, target, cap_hi, t_min);
    if !lat_tgt.is_finite() || lat_tgt < t_min {
        return latest;
    }
    let mut rev = vec![vec![]; n];
    for u in 0..n {
        for &v in &g.succ[u] {
            rev[v].push(u);
        }
    }
    let h = g.h_free(target);
    latest[target] = cap_hi;
    let mut hp = BinaryHeap::new();
    hp.push((cap_hi.to_bits(), target));
    while let Some((bits, v)) = hp.pop() {
        let lv = f64::from_bits(bits);
        if lv < latest[v] {
            continue;
        }
        let entry_v = inv(g, v, lv, t_min);
        if !entry_v.is_finite() || entry_v < t_min {
            continue;
        }
        for &u in &rev[v] {
            if !h[u].is_finite() {
                continue;
            }
            if entry_v > latest[u] {
                latest[u] = entry_v;
                hp.push((entry_v.to_bits(), u));
            }
        }
    }
    latest
}

fn r05() {
    let n_inst: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(3000);
    // (a) per-cell inverse: v1.5.1 latest entry versus the exact supremum
    let mut r = Rng(0x94d049bb133111eb);
    let (mut inv_n, mut inv_unsound, mut inv_max_short) = (0u64, 0u64, 0i64);
    let mut inv_example = None;
    for _ in 0..1500 {
        let inst = random_inst(&mut r);
        for w in 0..inst.g.n() {
            for _ in 0..60 {
                let t_cap = inst.t0 + 1.0 + r.unif() * 150.0;
                let t_min = inst.t0;
                let v = ble_v151(&inst.g, w, t_cap, t_min);
                let s = sup_entry_exact(&inst.g, w, t_cap, t_min);
                inv_n += 1;
                if s.is_finite() && (!v.is_finite() || v < s) {
                    inv_unsound += 1;
                    let short = if v.is_finite() { s.to_bits() as i64 - v.to_bits() as i64 } else { i64::MAX };
                    inv_max_short = inv_max_short.max(short);
                    if inv_example.is_none() {
                        inv_example = Some(format!("cell={w} free={} cap={t_cap:.17} v151={v:.17} exact_sup={s:.17}", inst.g.free[w]));
                    }
                }
            }
        }
    }
    println!("r05 inverse samples={inv_n} v151_below_exact_sup={inv_unsound} max_shortfall_ulps={inv_max_short}");
    if let Some(e) = inv_example {
        println!("r05 inverse_example {e}");
    }
    // (a2) adversarial: the cap just above a binade edge, the entry just below it
    let (mut adv_n, mut adv_bad, mut adv_max) = (0u64, 0u64, 0i64);
    let mut adv_ex = None;
    for &edge in &[4096.0f64, 8192.0, 16384.0, 32768.0, 65536.0, 131072.0] {
        for k in 0..400u64 {
            let t_cap = f64::from_bits(edge.to_bits() + k * 7 + (r.next() % 7));
            for _ in 0..40 {
                let f = 0.05 + r.unif() * 20.0;
                let d = if r.next() % 2 == 0 { 0.0 } else { r.unif() * 3.0 };
                let mut g = G::new(1);
                g.free = vec![f];
                if d > 0.0 {
                    let b = bin_fl(t_cap - f - d);
                    g.delay[0].insert(b, d);
                }
                let t_min = (t_cap - f - d - 30.0).max(0.0);
                let v = ble_v151(&g, 0, t_cap, t_min);
                let s = sup_entry_exact(&g, 0, t_cap, t_min);
                adv_n += 1;
                if s.is_finite() && (!v.is_finite() || v < s) {
                    adv_bad += 1;
                    let short = if v.is_finite() { s.to_bits() as i64 - v.to_bits() as i64 } else { i64::MAX };
                    adv_max = adv_max.max(short);
                    if adv_ex.is_none() {
                        adv_ex = Some(format!("cap={t_cap:.17} free={f:.17} delay={d:.17} v151={v:.17} exact_sup={s:.17}"));
                    }
                }
            }
        }
    }
    println!("r05 inverse_binade_edges samples={adv_n} v151_below_exact_sup={adv_bad} max_shortfall_ulps={adv_max}");
    if let Some(e) = adv_ex {
        println!("r05 inverse_binade_example {e}");
    }
    // (b) cost cap: largest T with fl(T - t0) <= U versus next_up(next_up(fl(t0 + U)))
    let (mut cap_n, mut cap_bad, mut cap_beyond_fl) = (0u64, 0u64, 0u64);
    for _ in 0..1_000_000 {
        let t0 = r.unif() * 90_000.0;
        let u = r.unif() * if r.next() % 2 == 0 { 200.0 } else { 90_000.0 };
        let v = next_up_nonneg(next_up_nonneg(t0 + u));
        let e = cap_exact(t0, u);
        cap_n += 1;
        if e > v {
            cap_bad += 1;
        }
        if e > t0 + u {
            cap_beyond_fl += 1;
        }
    }
    println!("r05 cap samples={cap_n} exact_cap_above_fl(t0+U)={cap_beyond_fl} exact_cap_above_v151_cap={cap_bad}");
    // (c) optimal-path survival with the runner-up as incumbent, per term
    let mut r = Rng(0xbf58476d1ce4e5b9);
    let names = ["v151_f_free", "v151_f_tgt", "v151_backward", "r04_bound", "exact_backward"];
    let mut cut = [0u64; 5];
    let mut tested = 0u64;
    let (wg, wt0, wt) = witness();
    let witness_inst = Inst { g: wg, t0: wt0, target: wt };
    let mut per_inst_cut: Vec<[bool; 5]> = Vec::new();
    for idx in 0..=n_inst {
        let inst = if idx == 0 { Inst { g: G { succ: witness_inst.g.succ.clone(), free: witness_inst.g.free.clone(), delay: witness_inst.g.delay.clone(), clo: witness_inst.g.clo.clone() }, t0: witness_inst.t0, target: witness_inst.target } } else { random_inst(&mut r) };
        let paths = enum_simple(&inst, 4000);
        if paths.len() < 2 {
            continue;
        }
        let t0 = inst.t0;
        let costs: Vec<f64> = paths.iter().map(|(_, ts)| (ts.last().unwrap() - t0).max(0.0)).collect();
        let bstar = costs.iter().cloned().fold(f64::INFINITY, f64::min);
        let runner = costs.iter().cloned().filter(|&c| c > bstar).fold(f64::INFINITY, f64::min);
        if !runner.is_finite() {
            continue;
        }
        tested += 1;
        let g = &inst.g;
        let h = g.h_free(inst.target);
        let env = g.env_row(inst.target);
        let tgt_free = g.free[inst.target];
        let tmax = paths.iter().map(|(_, ts)| *ts.last().unwrap()).fold(0.0f64, f64::max);
        let delta = ulp_at(2.0 * tmax.max(1.0));
        let pre_lo = pre_lo_exact(g, inst.target, delta);
        let suf = suffix_starts(g, inst.target);
        let lat_v151 = bprune(g, inst.target, next_up_nonneg(next_up_nonneg(t0 + runner)), t0, &ble_v151);
        let lat_exact = bprune(g, inst.target, cap_exact(t0, runner), t0, &sup_entry_exact);
        let mut this = [false; 5];
        for (p, ts) in paths.iter().zip(&costs).filter(|(_, &c)| c == bstar).map(|(pt, _)| (&pt.0, &pt.1)) {
            for k in 0..p.len() {
                let (u, tu) = (p[k], ts[k]);
                let gc = (tu - t0).max(0.0);
                if tu > lat_v151[u] {
                    this[2] = true;
                }
                if tu > lat_exact[u] {
                    this[4] = true;
                }
                if u == inst.target {
                    continue;
                }
                if next_down_pos(gc + h[u]) >= runner {
                    this[0] = true;
                }
                let pre = (h[u] - tgt_free).max(0.0);
                if next_down_pos((g.through_env_v151(inst.target, next_down_pos(tu + pre), &env) - t0).max(0.0)) >= runner {
                    this[1] = true;
                }
                if let Some(pl) = pre_lo[u] {
                    let lo = dy_floor_f64(Dy::from_f64(tu).add(pl));
                    if gc.max((env_exact_suffix(g, inst.target, lo, &suf) - t0).max(0.0)) >= runner {
                        this[3] = true;
                    }
                }
            }
        }
        if idx == 0 {
            println!("r05 witness optimum_cut_by {:?}", names.iter().zip(this).filter(|(_, c)| *c).map(|(n, _)| *n).collect::<Vec<_>>());
        }
        for i in 0..5 {
            if this[i] {
                cut[i] += 1;
            }
        }
        per_inst_cut.push(this);
    }
    for i in 0..5 {
        println!("r05 survival term={} instances_tested={tested} optimum_cut={}", names[i], cut[i]);
    }
    let mut failing_combos = Vec::new();
    for mask in 1u32..32 {
        if per_inst_cut.iter().any(|c| (0..5).any(|i| mask >> i & 1 == 1 && c[i])) {
            failing_combos.push(mask);
        }
    }
    println!("r05 combinations=31 failing={} safe_combinations={:?}", failing_combos.len(),
        (1u32..32).filter(|m| !failing_combos.contains(m)).map(|m| (0..5).filter(|i| m >> i & 1 == 1).map(|i| names[i]).collect::<Vec<_>>()).collect::<Vec<_>>());
}

// ---------- R06: stopping, brackets and termination ----------
#[derive(Clone, Copy, PartialEq, Debug)]
enum St {
    Exact,
    Unresolved,
}

/// Replica of the v1.5.1 SimpleCell multi-label A* core (incumbent from single-label Dijkstra,
/// envelope lower bound, optional backward pruning, expansion budget, bracket on stop).
/// `safe = false` uses the v1.5.1 f_free/f_tgt and two-ulp backward; `safe = true` uses g/f_R04
/// and the exact backward inverse with the exact cost cap.
fn astar(inst: &Inst, safe: bool, max_exp: usize) -> (St, f64, f64) {
    let g = &inst.g;
    let (t0, tgt, n) = (inst.t0, inst.target, inst.g.n());
    let h = g.h_free(tgt);
    // incumbent: single-label Dijkstra on through
    let mut dist = vec![f64::INFINITY; n];
    let mut pred = vec![usize::MAX; n];
    let mut hp = BinaryHeap::new();
    dist[0] = g.through_fl(0, t0);
    hp.push(Reverse((dist[0].to_bits(), 0usize)));
    while let Some(Reverse((b, u))) = hp.pop() {
        if f64::from_bits(b) > dist[u] {
            continue;
        }
        for &v in &g.succ[u] {
            let av = g.through_fl(v, dist[u]);
            if av < dist[v] {
                dist[v] = av;
                pred[v] = u;
                hp.push(Reverse((av.to_bits(), v)));
            }
        }
    }
    if !dist[tgt].is_finite() {
        return (St::Exact, f64::INFINITY, f64::INFINITY);
    }
    let mut path = vec![tgt];
    while *path.last().unwrap() != 0 {
        path.push(pred[*path.last().unwrap()]);
    }
    path.reverse();
    let mut best_u = g.replay_fl(&path, t0);
    // envelope lower bound (single-label Dijkstra on through_env_v151 of every cell)
    let envs: Vec<Option<Vec<f64>>> = (0..n).map(|c| g.env_row(c)).collect();
    let mut de = vec![f64::INFINITY; n];
    de[0] = g.through_fl(0, t0);
    let mut hp = BinaryHeap::new();
    hp.push(Reverse((de[0].to_bits(), 0usize)));
    while let Some(Reverse((b, u))) = hp.pop() {
        if f64::from_bits(b) > de[u] {
            continue;
        }
        for &v in &g.succ[u] {
            let av = g.through_env_v151(v, de[u], &envs[v]);
            if av < de[v] {
                de[v] = av;
                hp.push(Reverse((av.to_bits(), v)));
            }
        }
    }
    let env_lb = next_down_pos((de[tgt] - t0).max(0.0));
    // bounds
    let tmax_guess = t0 + best_u;
    let delta = ulp_at(2.0 * tmax_guess.max(1.0));
    let pre_lo = pre_lo_exact(g, tgt, delta);
    let suf = suffix_starts(g, tgt);
    let env_t = &envs[tgt];
    let f_of = |u: usize, t: f64| -> f64 {
        let gc = (t - t0).max(0.0);
        if u == tgt {
            return gc;
        }
        if safe {
            match pre_lo[u] {
                Some(pl) => gc.max((env_exact_suffix(g, tgt, dy_floor_f64(Dy::from_f64(t).add(pl)), &suf) - t0).max(0.0)),
                None => f64::INFINITY,
            }
        } else {
            let f_free = next_down_pos(gc + h[u]);
            let pre = (h[u] - g.free[tgt]).max(0.0);
            let f_tgt = next_down_pos((g.through_env_v151(tgt, next_down_pos(t + pre), env_t) - t0).max(0.0));
            f_free.max(f_tgt)
        }
    };
    let latest = if safe {
        bprune(g, tgt, cap_exact(t0, best_u), t0, &sup_entry_exact)
    } else {
        bprune(g, tgt, next_up_nonneg(next_up_nonneg(t0 + best_u)), t0, &ble_v151)
    };
    // multi-label A*
    let mut arena: Vec<(usize, usize, f64)> = Vec::new(); // (cell, parent, t_exit)
    let mut heap = BinaryHeap::new();
    let a0 = g.through_fl(0, t0);
    let f0 = f_of(0, a0);
    if f0 < best_u && a0 <= latest[0] {
        arena.push((0, usize::MAX, a0));
        heap.push(Reverse((f0.to_bits(), a0.to_bits(), 0usize)));
    }
    let mut exp = 0usize;
    let mut stop: Option<f64> = None;
    while let Some(Reverse((fb, _, idx))) = heap.pop() {
        let fv = f64::from_bits(fb);
        if fv >= best_u {
            break;
        }
        if exp >= max_exp {
            stop = Some(fv);
            break;
        }
        exp += 1;
        let (u, _, tu) = arena[idx];
        if tu > latest[u] {
            continue;
        }
        if u == tgt {
            let mut p = vec![];
            let mut k = idx;
            while k != usize::MAX {
                p.push(arena[k].0);
                k = arena[k].1;
            }
            p.reverse();
            let c = g.replay_fl(&p, t0);
            if c < best_u {
                best_u = c;
            }
            continue;
        }
        for &v in &g.succ[u] {
            let mut k = idx;
            let mut on_path = false;
            while k != usize::MAX {
                if arena[k].0 == v {
                    on_path = true;
                    break;
                }
                k = arena[k].1;
            }
            if on_path {
                continue;
            }
            let tv = g.through_fl(v, tu);
            if tv > latest[v] {
                continue;
            }
            let fc = f_of(v, tv);
            if fc >= best_u {
                continue;
            }
            arena.push((v, idx, tv));
            heap.push(Reverse((fc.to_bits(), tv.to_bits(), arena.len() - 1)));
        }
    }
    match stop {
        None => (St::Exact, best_u, best_u),
        Some(ff) => (St::Unresolved, next_down_pos(env_lb.max(ff.min(best_u)).min(best_u)), best_u),
    }
}

fn r06() {
    let n_inst: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(2000);
    for &(label, safe) in &[("v151", false), ("safe", true)] {
        for &budget in &[1_000_000usize, 50, 10, 3] {
            let mut r = Rng(0xd6e8feb86659fd93);
            let (mut n, mut exact, mut unres, mut wrong_exact, mut bad_bracket, mut env_bad) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
            for idx in 0..=n_inst {
                let inst = if idx == 0 {
                    let (g, t0, t) = witness();
                    Inst { g, t0, target: t }
                } else {
                    random_inst(&mut r)
                };
                let paths = enum_simple(&inst, 4000);
                if paths.is_empty() || paths.len() >= 4000 {
                    continue;
                }
                let bstar = paths.iter().map(|(_, ts)| (ts.last().unwrap() - inst.t0).max(0.0)).fold(f64::INFINITY, f64::min);
                let (st, l, u) = astar(&inst, safe, budget);
                n += 1;
                match st {
                    St::Exact => {
                        exact += 1;
                        if u.to_bits() != bstar.to_bits() {
                            wrong_exact += 1;
                        }
                    }
                    St::Unresolved => {
                        unres += 1;
                        if !(l <= bstar && bstar <= u) {
                            bad_bracket += 1;
                        }
                    }
                }
                if l > bstar {
                    env_bad += 1;
                }
            }
            println!("r06 bounds={label} budget={budget} instances={n} exact={exact} unresolved={unres} wrong_exact={wrong_exact} bracket_missing_optimum={bad_bracket} lower_above_optimum={env_bad}");
        }
    }
    // Walk depth cap counterexample: a 2-cycle of tiny free times lets a walk wait past a delay bin,
    // but each step advances only one ulp, so the cheaper walk needs more cells than floor(U/min_free)+1.
    let edge: f64 = 60.0 * 1400.0; // 84000 s, an in-range bin edge
    let u_ulp = ulp_at(edge.next_down());
    let f = 1.25 * u_ulp; // each fl step advances one ulp
    let d_big = 1.6e-6;
    let gap = 1.4e-6;
    let start_t = edge - gap;
    // cells: 0 start, 1 and 2 the 2-cycle, 3 target with delay d_big in bin 1399
    let mut g = G::new(4);
    g.free = vec![f, f, f, f];
    g.succ[0] = vec![1];
    g.succ[1] = vec![2, 3];
    g.succ[2] = vec![1];
    g.delay[3].insert(1399, d_big);
    let t0 = start_t;
    let direct = g.replay_fl(&[0, 1, 3], t0);
    // best walk: loop k times through (2,1) then exit to 3
    let mut best = (direct, 0usize);
    let mut t = g.through_fl(1, g.through_fl(0, t0));
    let mut k = 0usize;
    while k < 400_000 {
        let fin = g.through_fl(3, t);
        let c = (fin - t0).max(0.0);
        if c < best.0 {
            best = (c, k);
        }
        if g.d(3, bin_fl(t)) == 0.0 && bin_fl(t) > 1399 {
            break;
        }
        t = g.through_fl(1, g.through_fl(2, t));
        k += 1;
    }
    let cells = 3 + 2 * best.1;
    let cap_v151 = ((direct / f).floor() as u64).saturating_add(1);
    let tmax = t0 + direct;
    let delta = ulp_at(2.0 * tmax);
    println!(
        "r06 walk_cap free={f:e} ulp={u_ulp:e} direct_cost={direct:e} best_walk_cost={:e} loops={} cells={cells} v151_depth_cap={cap_v151} cut_by_v151_cap={} safe_rule_min_free_le_delta={} (delta={delta:e})",
        best.0, best.1, (cells as u64) > cap_v151, f <= delta
    );
    // zero-progress cycle: free below half an ulp, the (cell, time) state repeats exactly
    let mut gz = G::new(2);
    gz.free = vec![ulp_at(1.0e5) * 0.25, ulp_at(1.0e5) * 0.25];
    gz.succ[0] = vec![1];
    gz.succ[1] = vec![0];
    let t1 = gz.through_fl(1, gz.through_fl(0, 1.0e5));
    println!("r06 zero_progress_cycle start=100000 after_two_cells={t1} state_repeats={}", t1 == 1.0e5);
}

// ---------- R07: regret intervals, aggregation and censoring ----------
/// q10_theory.rs `trip_regret_interval` arithmetic (finite inputs).
fn regret_v151(c_lo: f64, c_hi: f64, l: f64, u: f64) -> (f64, f64) {
    let lo_raw = (c_lo - u).max(0.0);
    let hi_raw = (c_hi - l).max(0.0);
    let lo = if lo_raw > 0.0 { f64::from_bits(lo_raw.to_bits() - 1) } else { 0.0 };
    let hi = if hi_raw > 0.0 { f64::from_bits(hi_raw.to_bits() + 1) } else { 0.0 };
    (lo, hi)
}

/// q10_theory.rs `outward_mean_regret` arithmetic on (lo, hi) rows in the given order.
fn mean_v151(rows: &[(f64, f64)]) -> (f64, f64) {
    let (mut s_lo, mut s_hi) = (0.0f64, 0.0f64);
    for &(a, b) in rows {
        s_lo += a;
        s_hi += b;
    }
    let n = rows.len() as f64;
    let m_lo = (s_lo * (n * f64::EPSILON)).max(0.0);
    let m_hi = (s_hi * (n * f64::EPSILON)).max(0.0);
    let lo = ((s_lo - m_lo) / n).max(0.0);
    let hi = (s_hi + m_hi) / n;
    let lo = if lo > 0.0 { f64::from_bits(lo.to_bits() - 1) } else { 0.0 };
    let hi = if hi > 0.0 { f64::from_bits(hi.to_bits() + 1) } else { 0.0 };
    (lo, hi)
}

fn r07() {
    let mut r = Rng(0x8cb92ba72f3d8dd7);
    // (a) single-trip regret interval contains the exact regret [C - b*]+
    let (mut n_a, mut bad_a) = (0u64, 0u64);
    for _ in 0..2_000_000 {
        let b = r.unif() * 3000.0;
        let l = b - r.unif() * if r.next() % 3 == 0 { 0.0 } else { 50.0 };
        let u = b + r.unif() * if r.next() % 3 == 0 { 0.0 } else { 50.0 };
        let c = (b + (r.unif() - 0.3) * 4000.0).max(0.0);
        let (lo, hi) = regret_v151(c, c, l.max(0.0), u);
        let ex = Dy::from_f64(c).sub(Dy::from_f64(b));
        let ex = if ex.0 < 0 { Dy(0) } else { ex };
        n_a += 1;
        if Dy::from_f64(lo) > ex || Dy::from_f64(hi) < ex {
            bad_a += 1;
        }
    }
    println!("r07 trip_interval samples={n_a} exact_regret_outside={bad_a}");
    // (b) mean interval contains the exact mean for any summation order
    let (mut n_b, mut bad_b, mut perm_changes) = (0u64, 0u64, 0u64);
    for _ in 0..200 {
        let n = 1 + (r.next() % 30_000) as usize;
        let mut rows: Vec<(f64, f64)> = (0..n)
            .map(|_| {
                let lo = if r.next() % 4 == 0 { 0.0 } else { r.unif() * 5000.0 };
                (lo, lo + r.unif() * if r.next() % 5 == 0 { 0.0 } else { 300.0 })
            })
            .collect();
        let (sl, sh) = rows.iter().fold((Dy(0), Dy(0)), |(a, b), &(x, y)| (a.add(Dy::from_f64(x)), b.add(Dy::from_f64(y))));
        let (lo1, hi1) = mean_v151(&rows);
        // exact mean comparisons: lo1 * n <= sum_lo and hi1 * n >= sum_hi (exact products via repeated addition is too slow; use i128 multiply)
        let nn = n as i128;
        let ok1 = Dy::from_f64(lo1).0 * nn <= sl.0 && Dy::from_f64(hi1).0 * nn >= sh.0;
        // reverse and shuffle the order
        rows.reverse();
        for i in (1..rows.len()).rev() {
            let j = (r.next() % (i as u64 + 1)) as usize;
            rows.swap(i, j);
        }
        let (lo2, hi2) = mean_v151(&rows);
        let ok2 = Dy::from_f64(lo2).0 * nn <= sl.0 && Dy::from_f64(hi2).0 * nn >= sh.0;
        n_b += 2;
        if !ok1 {
            bad_b += 1;
        }
        if !ok2 {
            bad_b += 1;
        }
        if lo1 != lo2 || hi1 != hi2 {
            perm_changes += 1;
        }
    }
    println!("r07 mean_interval samples={n_b} exact_mean_outside={bad_b} order_changed_bounds={perm_changes}/200 (containment is what must hold)");
    // (c) censoring: the capped realized cost understates the true cost, so [C_capped - L]+ is not an upper bound
    let offer = 80_000.0;
    let capped = 86_400.0 - offer;
    let true_exit = 91_250.0;
    let true_cost = true_exit - offer;
    let (l, u) = (900.0, 1_000.0);
    let (lo, hi) = regret_v151(capped, capped, l, u);
    println!(
        "r07 censored_example offer={offer} capped_cost={capped} true_cost={true_cost} reported=[{lo},{hi}] true_regret_range=[{},{}] upper_violated={}",
        true_cost - u, true_cost - l, true_cost - l > hi
    );
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    match arg.as_str() {
        "r01" => r01(),
        "r02" => r02(),
        "r03" => r03_r04("r03"),
        "r04" => r03_r04("r04"),
        "r05" => r05(),
        "r06" => r06(),
        "r07" => r07(),
        _ => {
            eprintln!("usage: q13_lab r01|r02|r03 [N]|r04 [N]|r05 [N]|r06 [N]|r07");
            std::process::exit(2);
        }
    }
}
