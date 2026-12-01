//! Exact-rational coupled rank research law, separate from original IEEE city law.
use super::{Q, Z};
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
fn q(x: u64) -> Q {
    Q::int(x as i128)
}
fn half(x: u64) -> Q {
    Q::new(x as i128, 2)
}
fn text(x: Q) -> String {
    if x.1 == 1 {
        x.0.to_string()
    } else {
        format!("{}/{}", x.0, x.1)
    }
}
fn texts(x: &[Q]) -> Vec<String> {
    x.iter().map(|&a| text(a)).collect()
}
fn sum(x: impl Iterator<Item = Q>) -> Q {
    x.fold(Z, |a, b| a + b)
}
type Pair = [Q; 2];
fn loads(beta: &[Pair], flow: &[Q]) -> Pair {
    std::array::from_fn(|j| sum(beta.iter().zip(flow).map(|(b, &x)| b[j] * x)))
}
// Exact sufficient/necessary weighted max-min certificate on this
// nonnegative linear-constraint polytope. No binary64 tolerance.
fn certified(w: &[Q], send: &[Q], beta: &[Pair], supply: Pair, v: &[Q]) -> bool {
    let n = w.len();
    if v.len() != n || (0..n).any(|i| v[i] < Z || v[i] > send[i]) {
        return false;
    }
    let used = loads(beta, v);
    if (0..2).any(|j| used[j] > supply[j]) {
        return false;
    }
    (0..n).all(|i| {
        v[i] == send[i]
            || (0..2).any(|j| {
                beta[i][j] > Z
                    && used[j] == supply[j]
                    && (0..n).all(|k| beta[k][j] == Z || v[k] / w[k] <= v[i] / w[i])
            })
    })
}
fn allocate(
    w: &[Q],
    send: &[Q],
    beta: &[Pair],
    supply: Pair,
    trace: bool,
) -> (Vec<Q>, u64, Vec<Value>) {
    let n = w.len();
    assert!(n > 0 && n <= 4 && send.len() == n && beta.len() == n);
    let mut v = vec![Z; n];
    let mut active = (0..n).filter(|&i| send[i] > Z).collect::<Vec<_>>();
    let mut count = 0;
    let mut log = vec![];
    while !active.is_empty() {
        let used = loads(beta, &v);
        let mut step = active
            .iter()
            .map(|&i| (send[i] - v[i]) / w[i])
            .min()
            .unwrap();
        for j in 0..2 {
            let slope = sum(active.iter().map(|&i| beta[i][j] * w[i]));
            if slope > Z {
                step = step.min((supply[j] - used[j]) / slope);
            }
        }
        assert!(step >= Z);
        for &i in &active {
            v[i] = v[i] + step * w[i];
        }
        let used = loads(beta, &v);
        let tight = (0..2).filter(|&j| used[j] == supply[j]).collect::<Vec<_>>();
        if trace {
            log.push(json!({"step":text(step),"active_before":active,"saturated_destinations":tight,"flow_after":texts(&v)}));
        }
        let old = active.len();
        active.retain(|&i| v[i] != send[i] && !tight.iter().any(|&j| beta[i][j] > Z));
        assert!(active.len() < old);
        count += 1;
    }
    assert!(count <= n as u64);
    let used = loads(beta, &v);
    assert!((0..n).all(|i| v[i] >= Z && v[i] <= send[i]));
    assert!((0..2).all(|j| used[j] <= supply[j] && used[j] >= Z));
    for i in 0..n {
        if v[i] == send[i] {
            continue;
        }
        let tight = (0..2)
            .filter(|&j| beta[i][j] > Z && used[j] == supply[j])
            .collect::<Vec<_>>();
        assert!(!tight.is_empty());
        // Stronger certificate: all inputs sharing the freezing resource have
        // normalized throughput <= source i at freeze, except if another tight
        // resource is reached later. At least one such resource must exist.
        assert!(tight
            .iter()
            .any(|&j| (0..n).all(|k| beta[k][j] == Z || v[k] / w[k] <= v[i] / w[i])));
    }
    (v, count, log)
}
pub(super) fn static_oracle(workers: usize) -> Value {
    let w = [q(1), q(2), q(1)];
    let d = [q(10), q(10), q(4)];
    let b = [[q(1), Z], [half(1), half(1)], [Z, q(1)]];
    let a = [q(3), q(5)];
    let c = [q(4), q(5)];
    let (old, _, rounds) = allocate(&w, &d, &b, a, true);
    let (new, _, _) = allocate(&w, &d, &b, c, false);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap();
    let count = pool.install(|| {
        (1..=3usize)
            .into_par_iter()
            .map(|n| {
                let mut k = 0u64;
                for wi in 0..2usize.pow(n as u32) {
                    for ti in 0..3usize.pow(n as u32) {
                        for di in 0..3usize.pow(n as u32) {
                            let w = (0..n)
                                .map(|i| q(1 + ((wi >> i) & 1) as u64))
                                .collect::<Vec<_>>();
                            let b = (0..n)
                                .map(|i| {
                                    let x = half((ti / 3usize.pow(i as u32) % 3) as u64);
                                    [x, q(1) - x]
                                })
                                .collect::<Vec<_>>();
                            let d = (0..n)
                                .map(|i| q(2 * (di / 3usize.pow(i as u32) % 3) as u64))
                                .collect::<Vec<_>>();
                            for s in [[0, 0], [1, 2], [3, 5], [9, 9]] {
                                let (v, _, _) = allocate(&w, &d, &b, s.map(q), false);
                                assert_eq!(sum(v.iter().copied()), sum(loads(&b, &v).into_iter()));
                                k += 1;
                            }
                        }
                    }
                }
                k
            })
            .sum::<u64>()
    });
    json!({"example":{"priority_weights":texts(&w),"send_caps":texts(&d),"beta_turning":b.iter().map(|r|texts(r)).collect::<Vec<_>>(),
 "base_supplies":texts(&a),"base_flow":texts(&old),"base_downstream":texts(&loads(&b,&old)),"base_rounds":rounds,
 "relieved_supplies":texts(&c),"relieved_flow":texts(&new),"relieved_downstream":texts(&loads(&b,&new)),
 "physical_total_flow_gain":text(sum(new.into_iter())-sum(old.into_iter()))},"finite_exact_assertions_checked":count})
}
#[derive(Clone, Copy, Debug)]
struct Head {
    mass: u64,
    sig: [u64; 4],
    birth: [u64; 2],
}
impl Head {
    fn beta(self) -> Pair {
        [half(self.sig[0]), q(1) - half(self.sig[0])]
    }
    fn gamma(self) -> Pair {
        let b = self.beta();
        [b[0] * q(self.sig[1]), b[1] * q(self.sig[2])]
    }
    fn ready(self) -> Q {
        q(self.sig[3])
    }
}
#[derive(Clone)]
struct Case {
    name: String,
    heads: [Vec<Head>; 4],
    w: [Q; 4],
    send: [Q; 4],
    supply: Pair,
    free: Pair,
    space: Pair,
    horizon: Q,
}
fn cases(big: bool) -> Vec<Case> {
    let mut out = vec![];
    // Long, genuinely coupled, constant hydraulic runs; each head retains
    // distinct owner/birth. Two destinations, including mixed heads.
    if big {
        for seed in 0..4u64 {
            let heads = std::array::from_fn(|i| {
                (0..8192u64)
                    .map(|k| Head {
                        mass: 1 + (k * 7 + i as u64 + seed) % 7, // positive, varying by source
                        sig: [[2, 1, 0, 1][i], 1 + (i % 2) as u64, 2, 0],
                        birth: [(k + seed) % 257, (k * 3 + i as u64) % 251],
                    })
                    .collect()
            });
            out.push(Case {
                name: format!("long-shared-{seed}"),
                heads,
                w: [q(1), q(2), q(1), q(1)],
                send: [q(4); 4],
                supply: [q(3), q(5)],
                free: [q(200000); 2],
                space: [q(500000); 2],
                horizon: q(50000),
            });
        }
    } else {
        for k in 0..16u64 {
            let heads = std::array::from_fn(|i| {
                (0..8u64)
                    .map(|h| {
                        let run = if k % 4 == 0 { h } else { h / 2 };
                        Head {
                            mass: 1 + (h + i as u64 + k) % 3,
                            sig: [
                                (run + i as u64 + k) % 3,
                                1 + (run + i as u64) % 2,
                                1 + (run + k) % 2,
                                if k % 3 == 0 { 2 * run } else { 0 },
                            ],
                            birth: [h + 1, h + 11],
                        }
                    })
                    .collect()
            });
            out.push(Case {
                name: format!("mixed-{k}"),
                heads,
                w: [q(1), q(2), q(1), q(1)],
                send: [q(2), q(3), q(2), q(if k % 5 == 0 { 0 } else { 2 })],
                supply: [q(1 + k % 4), q(2 + k % 3)],
                free: [q(if k % 6 == 0 { 0 } else { 8 + k }), q(12 + k)],
                space: [q(20 + k), q(if k % 7 == 0 { 0 } else { 14 + k })],
                horizon: q(12 + k % 5),
            });
        }
    }
    out
}
// Adversary: every adjacent head has a different footprint signature.
// Rates still couple through shared receiving links. Do not claim run
// compression where R=H. Some cases exhaust storage before demand.
fn varied_cases() -> Vec<Case> {
    (0..4u64)
        .map(|seed| Case {
            name: format!("varied-footprint-{seed}"),
            heads: std::array::from_fn(|i| {
                (0..1024u64)
                    .map(|k| Head {
                        mass: 1 + (k + i as u64 + seed) % 5,
                        sig: [if i < 2 { 2 } else { 0 }, 1 + k % 2, 2 - k % 2, 0],
                        birth: [(k + seed) % 257, (k + i as u64) % 251],
                    })
                    .collect()
            }),
            w: [q(1), q(2), q(1), q(2)],
            send: [q(4); 4],
            supply: [q(3), q(3)],
            free: [q(10000); 2],
            space: if seed < 2 {
                [q(30000); 2]
            } else {
                [q(3000), q(5000)]
            },
            horizon: q(10000),
        })
        .collect()
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn sig_eq(a: &[u64; 4], b: &[u64; 4]) -> bool {
    use std::arch::x86_64::*;
    let x = unsafe { _mm256_loadu_si256(a.as_ptr().cast()) };
    let y = unsafe { _mm256_loadu_si256(b.as_ptr().cast()) };
    _mm256_movemask_epi8(_mm256_cmpeq_epi64(x, y)) == -1
}
fn avx_available() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        std::is_x86_feature_detected!("avx2")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}
fn same_sig(a: &[u64; 4], b: &[u64; 4], avx: bool) -> bool {
    #[cfg(target_arch = "x86_64")]
    if avx {
        return unsafe { sig_eq(a, b) };
    }
    a == b
}
struct Index {
    prefix: Vec<Q>,
    end: Vec<usize>,
    runs: u64,
    lanes: u64,
}
impl Index {
    fn new(h: &[Head], avx: bool) -> Self {
        let mut prefix = Vec::with_capacity(h.len() + 1);
        prefix.push(Z);
        for a in h {
            assert!(a.mass > 0 && a.sig[0] <= 2 && a.sig[1] > 0 && a.sig[2] > 0);
            prefix.push(*prefix.last().unwrap() + q(a.mass))
        }
        let mut end = vec![0; h.len()];
        let mut runs = 0;
        let mut lanes = 0;
        for i in (0..h.len()).rev() {
            let same = if i + 1 < h.len() {
                if avx {
                    lanes += 4;
                }
                same_sig(&h[i].sig, &h[i + 1].sig, avx)
            } else {
                false
            };
            end[i] = if same {
                end[i + 1]
            } else {
                runs += 1;
                i + 1
            };
        }
        Self {
            prefix,
            end,
            runs,
            lanes,
        }
    }
    fn pos(&self, x: Q) -> usize {
        self.prefix.partition_point(|p| *p <= x) - 1
    }
}
#[derive(Default)]
struct Work {
    solves: u64,
    rounds: u64,
    intervals: u64,
    idles: u64,
    emitted_intervals: u64,
    rows: u64,
}
fn hash_q(d: &mut Sha256, x: Q) {
    d.update(x.0.to_le_bytes());
    d.update(x.1.to_le_bytes());
}
// Explicit exact-real marked event row and deterministic order.
fn emit(d: &mut Sha256, w: &mut Work, case: &Case, i: usize, k: usize, a: Q, b: Q, m: Q) {
    let h = case.heads[i][k];
    let beta = h.beta();
    for j in 0..2 {
        let x = m * beta[j];
        if x == Z {
            continue;
        }
        for k in [i as u64, k as u64, j as u64, h.sig[j + 1], h.birth[j]] {
            d.update(k.to_le_bytes())
        }
        for y in [a, b, x, x * q(h.birth[j])] {
            hash_q(d, y)
        }
        w.rows += 1;
    }
}
fn reconstruct(
    d: &mut Sha256,
    w: &mut Work,
    c: &Case,
    idx: &[Index; 4],
    t: Q,
    h: Q,
    x: [Q; 4],
    r: &[Q],
) {
    let mut p = std::array::from_fn::<_, 4, _>(|i| idx[i].pos(x[i]));
    let mut a = t;
    let end = t + h;
    // Four-way boundary merge, no event array, independent of allocator.
    while a < end {
        let mut b = end;
        for i in 0..4 {
            if r[i] > Z {
                let crossing = t + (idx[i].prefix[p[i] + 1] - x[i]) / r[i];
                b = b.min(crossing);
            }
        }
        assert!(b > a);
        for i in 0..4 {
            if r[i] > Z {
                emit(d, w, c, i, p[i], a, b, r[i] * (b - a));
            }
        }
        w.emitted_intervals += 1;
        for i in 0..4 {
            if r[i] > Z && t + (idx[i].prefix[p[i] + 1] - x[i]) / r[i] == b {
                p[i] += 1;
            }
        }
        a = b;
    }
}
fn solve(c: &Case, macro_mode: bool, full: bool, avx: bool) -> Value {
    solve_impl(c, macro_mode, full, avx, false)
}
fn solve_impl(c: &Case, macro_mode: bool, full: bool, avx: bool, cert: bool) -> Value {
    let idx: [Index; 4] = std::array::from_fn(|i| Index::new(&c.heads[i], avx));
    let mut x = [Z; 4];
    let mut t = Z;
    let mut free = c.free;
    let mut space = c.space;
    let mut d = Sha256::new();
    let mut work = Work::default();
    let mut previous: Option<Vec<Q>> = None;
    let mut cert_checks = 0u64;
    let mut cert_hits = 0u64;

    while t < c.horizon {
        let p: [usize; 4] = std::array::from_fn(|i| idx[i].pos(x[i]));
        let mut send = [Z; 4];
        let mut beta = [[Z; 2]; 4];
        let mut gamma = [[Z; 2]; 4];
        let mut future = None;
        for i in 0..4 {
            if let Some(&h) = c.heads[i].get(p[i]) {
                if h.ready() <= t {
                    send[i] = c.send[i];
                    beta[i] = h.beta();
                    gamma[i] = h.gamma();
                } else {
                    future = Some(future.map_or(h.ready(), |v: Q| v.min(h.ready())));
                }
            }
        }
        let supply = std::array::from_fn(|j| {
            if free[j] > Z && space[j] > Z {
                c.supply[j]
            } else {
                Z
            }
        });
        let reuse = if cert {
            if let Some(v) = previous.as_ref() {
                cert_checks += 1;
                certified(&c.w, &send, &beta, supply, v)
            } else {
                false
            }
        } else {
            false
        };
        let r = if reuse {
            cert_hits += 1;
            previous.as_ref().unwrap().clone()
        } else {
            let (r, rounds, _) = allocate(&c.w, &send, &beta, supply, false);
            work.solves += 1;
            work.rounds += rounds;
            r
        };
        if cert {
            previous = Some(r.clone());
        }

        if r.iter().all(|&v| v == Z) {
            if let Some(f) = future {
                if f < c.horizon {
                    assert!(f > t);
                    t = f;
                    work.idles += 1;
                    continue;
                }
            }
            break;
        }
        let dm = loads(&beta, &r);
        let ds = loads(&gamma, &r);
        let mut h = c.horizon - t;
        if let Some(f) = future {
            h = h.min(f - t)
        }
        for i in 0..4 {
            if r[i] > Z {
                let k = if macro_mode {
                    idx[i].end[p[i]]
                } else {
                    p[i] + 1
                };
                h = h.min((idx[i].prefix[k] - x[i]) / r[i]);
            }
        }
        for j in 0..2 {
            if dm[j] > Z {
                h = h.min(free[j] / dm[j])
            }
            if ds[j] > Z {
                h = h.min(space[j] / ds[j])
            }
        }
        assert!(h > Z);
        if full {
            if macro_mode {
                reconstruct(&mut d, &mut work, c, &idx, t, h, x, &r);
            } else {
                for i in 0..4 {
                    if r[i] > Z {
                        emit(&mut d, &mut work, c, i, p[i], t, t + h, r[i] * h)
                    }
                }
                work.emitted_intervals += 1;
            }
        }
        for i in 0..4 {
            x[i] = x[i] + r[i] * h;
            assert!(x[i] <= *idx[i].prefix.last().unwrap());
        }
        for j in 0..2 {
            free[j] = free[j] - dm[j] * h;
            space[j] = space[j] - ds[j] * h;
            assert!(free[j] >= Z && space[j] >= Z);
        }
        t = t + h;
        work.intervals += 1;
        assert!(
            work.solves + cert_hits <= 2 * c.heads.iter().map(Vec::len).sum::<usize>() as u64 + 8
        );
    }
    // Independent final marked prefix census (query and full both compute it).
    let mut mass = [Z; 2];
    let mut birth = [Z; 2];
    let mut length = [Z; 2];
    for i in 0..4 {
        let mut rem = x[i];
        for &h in &c.heads[i] {
            if rem == Z {
                break;
            }
            let y = rem.min(q(h.mass));
            let b = h.beta();
            for j in 0..2 {
                let a = y * b[j];
                mass[j] = mass[j] + a;
                birth[j] = birth[j] + a * q(h.birth[j]);
                length[j] = length[j] + a * q(h.sig[j + 1]);
            }
            rem = rem - y;
        }
        assert_eq!(rem, Z);
    }
    for j in 0..2 {
        assert_eq!(mass[j], c.free[j] - free[j]);
        assert_eq!(length[j], c.space[j] - space[j]);
    }
    assert_eq!(sum(x.into_iter()), sum(mass.into_iter()));
    let mut out = json!({"name":c.name,"end_rank":texts(&x),"free":texts(&free),"space":texts(&space),"end_clock":text(t),"mass":texts(&mass),"birth":texts(&birth),"length":texts(&length),
 "stream_sha256":if full{Some(format!("{:x}",d.finalize()))}else{None},"explicit_intervals":work.emitted_intervals,"explicit_rows":work.rows,
 "work":{"allocator_calls":work.solves,"allocator_rounds":work.rounds,"integration_intervals":work.intervals,"idle_jumps":work.idles,
 "runs":idx.iter().map(|x|x.runs).sum::<u64>(),"avx2_lanes":idx.iter().map(|x|x.lanes).sum::<u64>(),
 "index_bytes":idx.iter().map(|x|x.prefix.capacity()*std::mem::size_of::<Q>()+x.end.capacity()*std::mem::size_of::<usize>()).sum::<usize>()}});
    if cert {
        out["work"]["certificate_checks"] = json!(cert_checks);
        out["work"]["certificate_hits"] = json!(cert_hits);
    }
    out
}
pub(super) fn run(
    mode: &str,
    size: &str,
    workers: usize,
) -> Result<Value, Box<dyn std::error::Error>> {
    if ![
        "head-query",
        "macro-query",
        "macro-avx-query",
        "head-full",
        "macro-full",
        "macro-avx-full",
    ]
    .contains(&mode)
        || !["small", "large"].contains(&size)
        || ![1, 4].contains(&workers)
    {
        return Err("coupled mode size workers".into());
    }
    let macro_mode = mode.starts_with("macro");
    let full = mode.ends_with("full");
    let avx = mode.contains("avx") && avx_available();
    let cs = cases(size == "large");
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    let runs = pool.install(|| {
        cs.par_iter()
            .map(|c| solve(c, macro_mode, full, avx))
            .collect::<Vec<_>>()
    });
    Ok(
        json!({"scope":"exact rational coupled rank with fixed within-tick send/receive, two destinations, four sources, immutable marked heads; not original binary64 city law",
 "mode":mode,"size":size,"workers":workers,"runs":runs}),
    )
}
pub(super) fn cert_run(
    mode: &str,
    size: &str,
    workers: usize,
) -> Result<Value, Box<dyn std::error::Error>> {
    if !["baseline", "certificate"].contains(&mode)
        || !["small", "varied"].contains(&size)
        || ![1, 4].contains(&workers)
    {
        return Err("certificate mode/size/workers".into());
    }
    let cs = if size == "small" {
        cases(false)
    } else {
        varied_cases()
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    let runs = pool.install(|| {
        cs.par_iter()
            .map(|c| solve_impl(c, true, true, false, mode == "certificate"))
            .collect::<Vec<_>>()
    });
    Ok(
        json!({"scope":"exact rational certificate at every changed hydraulic signature, full marked stream; no original IEEE or cap equivalence","mode":mode,"size":size,"workers":workers,"runs":runs}),
    )
}
pub(super) fn input() -> Value {
    let cs = cases(false);
    json!(cs.iter().map(|c|json!({"name":c.name,"w":texts(&c.w),"send":texts(&c.send),"supply":texts(&c.supply),"free":texts(&c.free),"space":texts(&c.space),"horizon":text(c.horizon),
 "heads":c.heads.iter().map(|hs|hs.iter().map(|h|json!({"mass":h.mass,"sig":h.sig,"birth":h.birth})).collect::<Vec<_>>()).collect::<Vec<_>>()})).collect::<Vec<_>>())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_coupled_mode_parity() {
        for c in cases(false) {
            let mut a = solve(&c, false, true, false);
            let mut b = solve(&c, true, true, avx_available());
            a.as_object_mut().unwrap().remove("work");
            b.as_object_mut().unwrap().remove("work");
            assert_eq!(a, b);
        }
    }
    #[test]
    fn large_shared_rate_macro_reduces_actual_allocator_calls() {
        let c = &cases(true)[0];
        let a = solve(c, false, false, false);
        let b = solve(c, true, false, false);
        assert_eq!(a["end_rank"], b["end_rank"]);
        assert_eq!(a["mass"], b["mass"]);
        assert_eq!(a["birth"], b["birth"]);
        assert!(
            b["work"]["allocator_calls"].as_u64().unwrap() * 100
                < a["work"]["allocator_calls"].as_u64().unwrap()
        );
    }
    #[test]
    fn certified_rate_reuse_never_accepts_infeasible_or_unfair() {
        let w = [q(1), q(1)];
        let send = [q(3), q(3)];
        let beta = [[q(1), Z], [q(1), Z]];
        let supply = [q(2), Z];
        assert!(certified(&w, &send, &beta, supply, &[q(1), q(1)]));
        assert!(!certified(&w, &send, &beta, supply, &[q(2), q(1)]));
        assert!(!certified(&w, &send, &beta, supply, &[q(2), Z]));
        assert!(!certified(&w, &send, &beta, supply, &[Z, Z]));
        for c in cases(false).into_iter().chain(varied_cases()) {
            let mut a = solve_impl(&c, true, true, false, false);
            let mut b = solve_impl(&c, true, true, false, true);
            if c.name.starts_with("varied") {
                assert!(b["work"]["certificate_hits"].as_u64().unwrap() > 100);
            }
            a.as_object_mut().unwrap().remove("work");
            b.as_object_mut().unwrap().remove("work");
            assert_eq!(a, b);
        }
    }
    #[test]
    fn static_exact_cases() {
        assert_eq!(static_oracle(4)["finite_exact_assertions_checked"], 24696);
    }
}
