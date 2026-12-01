//! Exact bounded integer-rank single-source FIFO research primitive.
//! Not a replacement for the binary64 multi-source city event loop.
use super::Q;
use rayon::prelude::*;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy)]
struct Head {
    mass: u64,
    dest: usize,
    foot: u64,
    birth: u64,
}
#[derive(Clone, Copy)]
struct Quota {
    horizon: u64,
    limits: [u64; 4],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ResultRow {
    mass: u64,
    birth: u64,
    usage: [u64; 4],
    full: u64,
    partial: u64,
}
#[derive(Clone, Copy, Default)]
struct Prefix {
    mass: u64,
    birth: u64,
    usage: [u64; 4],
}
fn add(a: u64, b: u64) -> u64 {
    a.checked_add(b).unwrap()
}
fn mul(a: u64, b: u64) -> u64 {
    a.checked_mul(b).unwrap()
}
fn extend(mut p: Prefix, h: Head, x: u64) -> Prefix {
    p.mass = add(p.mass, x);
    p.birth = add(p.birth, mul(x, h.birth));
    p.usage[h.dest] = add(p.usage[h.dest], x);
    p.usage[h.dest + 2] = add(p.usage[h.dest + 2], mul(x, h.foot));
    p
}
fn tail(p: Prefix, h: Head, q: Quota) -> u64 {
    h.mass
        .min(q.horizon - p.mass)
        .min(q.limits[h.dest] - p.usage[h.dest])
        .min((q.limits[h.dest + 2] - p.usage[h.dest + 2]) / h.foot)
}
fn result(p: Prefix, full: usize, partial: u64) -> ResultRow {
    ResultRow {
        mass: p.mass,
        birth: p.birth,
        usage: p.usage,
        full: full as u64,
        partial,
    }
}
fn scan(heads: &[Head], q: Quota) -> (ResultRow, u64) {
    let mut p = Prefix::default();
    for (i, &h) in heads.iter().enumerate() {
        let x = tail(p, h, q);
        p = extend(p, h, x);
        if x < h.mass {
            return (result(p, i, x), (i + 1) as u64);
        }
    }
    (result(p, heads.len(), 0), heads.len() as u64)
}
struct Index<'a> {
    heads: &'a [Head],
    prefix: Vec<Prefix>,
    signed_domain: bool,
}
impl<'a> Index<'a> {
    fn build(heads: &'a [Head]) -> Self {
        let mut prefix = Vec::with_capacity(heads.len() + 1);
        prefix.push(Prefix::default());
        for &h in heads {
            assert!(h.mass > 0 && h.foot > 0 && h.dest < 2);
            prefix.push(extend(*prefix.last().unwrap(), h, h.mass));
        }
        let signed_domain = prefix
            .last()
            .unwrap()
            .usage
            .iter()
            .all(|&v| v <= i64::MAX as u64);
        Self {
            heads,
            prefix,
            signed_domain,
        }
    }
    fn query(&self, q: Quota, avx: bool) -> (ResultRow, u64, u64) {
        let avx = avx && self.signed_domain && q.limits.iter().all(|&v| v <= i64::MAX as u64);
        let (mut lo, mut hi, mut probes, mut lanes) = (0, self.prefix.len(), 0, 0);
        while hi - lo > 1 {
            let k = lo + (hi - lo) / 2;
            let p = self.prefix[k];
            probes += 1;
            let feasible = if avx {
                lanes += 4;
                vector_le(&p.usage, &q.limits)
            } else {
                p.usage.iter().zip(q.limits).all(|(&a, b)| a <= b)
            };
            if p.mass <= q.horizon && feasible {
                lo = k
            } else {
                hi = k
            }
        }
        let p = self.prefix[lo];
        let (p, x) = if lo < self.heads.len() {
            let h = self.heads[lo];
            let x = tail(p, h, q);
            (extend(p, h, x), x)
        } else {
            (p, 0)
        };
        (result(p, lo, x), probes, lanes)
    }
}
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn avx_le(a: &[u64; 4], b: &[u64; 4]) -> bool {
    use std::arch::x86_64::*;
    // Safety: each load covers exactly 32 bytes in an initialized array.
    let x = unsafe { _mm256_loadu_si256(a.as_ptr().cast()) };
    let y = unsafe { _mm256_loadu_si256(b.as_ptr().cast()) };
    _mm256_movemask_epi8(_mm256_cmpgt_epi64(x, y)) == 0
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
fn vector_le(a: &[u64; 4], b: &[u64; 4]) -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        // Caller established AVX2 and signed domain.
        return unsafe { avx_le(a, b) };
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        a.iter().zip(b).all(|(x, y)| x <= y)
    }
}
fn make_heads() -> Vec<Head> {
    (0..32768u64)
        .map(|i| Head {
            mass: 1 + (i * 17) % 31,
            dest: ((i * 7 + i / 13) % 2) as usize,
            foot: 1 + i % 3,
            birth: i % 257,
        })
        .collect()
}
fn queries(total: u64) -> Vec<Quota> {
    (0..2048u64)
        .map(|i| Quota {
            horizon: (i * 7919 + 17) % (total + 1),
            limits: [
                (i * 3253 + 31) % (total + 1),
                (i * 7411 + 13) % (total + 1),
                (i * 15527 + 5) % (2 * total + 1),
                (i * 10169 + 7) % (2 * total + 1),
            ],
        })
        .collect()
}
fn hash_rows(rows: &[ResultRow]) -> String {
    let mut h = Sha256::new();
    for r in rows {
        for v in [
            r.mass, r.birth, r.usage[0], r.usage[1], r.usage[2], r.usage[3], r.full, r.partial,
        ] {
            h.update(v.to_le_bytes())
        }
    }
    format!("{:x}", h.finalize())
}
pub(super) fn rank_run(mode: &str, workers: usize) -> Result<Value, Box<dyn std::error::Error>> {
    if !["scan", "prefix", "prefix-avx"].contains(&mode) || ![1, 4].contains(&workers) {
        return Err("rank mode/workers".into());
    }
    let avx = mode == "prefix-avx" && avx_available();
    let heads = make_heads();
    let total = heads.iter().map(|h| h.mass).sum::<u64>();
    let qs = queries(total);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()?;
    let index = (mode != "scan").then(|| Index::build(&heads));
    let records = pool.install(|| {
        qs.par_iter()
            .map(|&q| {
                if let Some(index) = &index {
                    index.query(q, avx)
                } else {
                    let (r, n) = scan(&heads, q);
                    (r, n, 0)
                }
            })
            .collect::<Vec<_>>()
    });
    let rows = records.iter().map(|x| x.0).collect::<Vec<_>>();
    let visits = records.iter().map(|x| x.1).sum::<u64>();
    let lanes = records.iter().map(|x| x.2).sum::<u64>();
    // Explicit event materialization lower witness: all heads served.
    let q = Quota {
        horizon: total,
        limits: [u64::MAX; 4],
    };
    let full = scan(&heads, q).0;
    assert_eq!(full.full, 32768);
    Ok(
        json!({"scope":"integer rank lattice, single source all ready, unit rate, two destinations, static quotas; no original city equivalence",
        "heads":heads.len(),"queries":qs.len(),"full_stream_event_lower_bound":full.full,
        "mass_total":total,"result_sha256":hash_rows(&rows),"work_probes":visits,
        "avx2_lanes":lanes,"index_bytes":index.as_ref().map_or(0,|x|x.prefix.capacity()*std::mem::size_of::<Prefix>()),
        "mode":mode,"workers":workers,"avx2_active":avx}),
    )
}

// Lazy exact head event for the unit-rate lattice: owner ordinal, destination,
// footprint, start tick, end tick, served mass, birth stamp, birth moment.
// All heads ready at zero, no rate change, no original binary64 claim.
type Event = [u64; 8];
impl Index<'_> {
    fn event_at(&self, r: ResultRow, k: usize) -> Option<Event> {
        if k >= self.heads.len() {
            return None;
        }
        let x = if k < (r.full as usize) {
            self.heads[k].mass
        } else if k == r.full as usize {
            r.partial
        } else {
            0
        };
        if x == 0 {
            return None;
        }
        let h = self.heads[k];
        let t = self.prefix[k].mass;
        Some([
            k as u64,
            h.dest as u64,
            h.foot,
            t,
            add(t, x),
            x,
            h.birth,
            mul(x, h.birth),
        ])
    }
}
fn reference_events(heads: &[Head], q: Quota, mut emit: impl FnMut(Event)) -> u64 {
    // Independent explicit stream: remaining budgets are decremented, not
    // prefix searched or read from an index.
    let (mut horizon, mut caps, mut t, mut n) = (q.horizon, q.limits, 0u64, 0u64);
    for (i, h) in heads.iter().enumerate() {
        let x = std::cmp::min(
            h.mass,
            std::cmp::min(
                horizon,
                std::cmp::min(caps[h.dest], caps[h.dest + 2] / h.foot),
            ),
        );
        if x == 0 {
            break;
        }
        emit([
            i as u64,
            h.dest as u64,
            h.foot,
            t,
            t + x,
            x,
            h.birth,
            x * h.birth,
        ]);
        horizon -= x;
        caps[h.dest] -= x;
        caps[h.dest + 2] -= x * h.foot;
        t += x;
        n += 1;
        if x < h.mass {
            break;
        }
    }
    n
}
pub(super) fn stream_check() -> Value {
    let heads = make_heads();
    let idx = Index::build(&heads);
    let total = idx.prefix.last().unwrap().mass;
    let mut qs = vec![
        Quota {
            horizon: total,
            limits: [u64::MAX; 4],
        },
        Quota {
            horizon: 0,
            limits: [u64::MAX; 4],
        },
        Quota {
            horizon: idx.prefix[1].mass + 1,
            limits: [u64::MAX; 4],
        },
    ];
    qs.extend(queries(total).into_iter().step_by(64));
    let mut digest = Sha256::new();
    let (mut events, mut partial_cases) = (0u64, 0u64);
    let mut case_counts = vec![];
    for q in &qs {
        let r = idx.query(*q, false).0;
        let mut k = 0usize;
        let mut mass = 0u64;
        let mut birth = 0u64;
        let count = reference_events(&heads, *q, |event| {
            assert_eq!(idx.event_at(r, k), Some(event));
            for v in event {
                digest.update(v.to_le_bytes())
            }
            mass += event[5];
            birth += event[7];
            k += 1;
        });
        assert_eq!(idx.event_at(r, k), None);
        assert_eq!(count, r.full + u64::from(r.partial > 0));
        assert_eq!((mass, birth), (r.mass, r.birth));
        if r.partial > 0 {
            partial_cases += 1;
        }
        events += count;
        case_counts.push(count);
        digest.update(count.to_le_bytes());
    }
    assert_eq!(case_counts[0], 32768);
    assert_eq!(case_counts[1], 0);
    assert!(partial_cases > 0);
    json!({"scope":"unit-rate integer rank single-source immutable marks, no continuous binary64 city equivalence",
        "heads":heads.len(),"cases":qs.len(),"explicit_events_checked":events,"partial_cases":partial_cases,
        "case_event_counts":case_counts,"all_marked_event_fields_equal":true,
        "digest":format!("{:x}",digest.finalize()),"full_stream_materialization_lower_bound":case_counts[0]})
}

fn choose(n: u32, k: u32) -> i128 {
    (1..=k).fold(1i128, |v, j| {
        v.checked_mul((n + 1 - j) as i128).unwrap() / j as i128
    })
}
fn moments(a: &[i128], r: u32) -> i128 {
    a.iter()
        .enumerate()
        .map(|(i, &m)| m.checked_mul((i as i128).pow(r)).unwrap())
        .sum()
}
fn departure(a: &[i128]) -> (i128, i128) {
    let (mut m, mut b, mut q) = (0, 0, 2);
    for (i, &v) in a.iter().enumerate() {
        let x = v.min(q);
        q -= x;
        m += x;
        b += x * i as i128;
        if q == 0 {
            break;
        }
    }
    assert_eq!(q, 0);
    (m, b)
}
fn rank(mut a: Vec<Vec<Q>>) -> usize {
    let mut r = 0;
    for j in 0..a[0].len() {
        let Some(k) = (r..a.len()).find(|&k| a[k][j] != Q::int(0)) else {
            continue;
        };
        a.swap(r, k);
        if a[r][j] < Q::int(0) {
            for x in &mut a[r] {
                *x = Q::int(0) - *x
            }
        }
        let p = a[r][j];
        for x in &mut a[r] {
            *x = *x / p
        }
        let pivot = a[r].clone();
        for k in 0..a.len() {
            if k != r {
                let v = a[k][j];
                for (c, &p) in a[k].iter_mut().zip(&pivot) {
                    *c = *c - v * p
                }
            }
        }
        r += 1;
        if r == a.len() {
            break;
        }
    }
    r
}
pub(super) fn witnesses() -> Value {
    let cases=(0..=10u32).map(|p|{
        let plus=(0..=p+1).map(|i|(2+if i%2==0{1}else{-1})*choose(p+1,i)).collect::<Vec<_>>();
        let minus=(0..=p+1).map(|i|(2-if i%2==0{1}else{-1})*choose(p+1,i)).collect::<Vec<_>>();
        let eq=(0..=p).map(|r|moments(&plus,r)==moments(&minus,r)).collect::<Vec<_>>();
        assert!(eq.iter().all(|&x|x));assert!(plus.iter().chain(&minus).all(|&x|x>0));
        let a=departure(&plus);let b=departure(&minus);
        assert_eq!(a,(2,0));assert_eq!(b,(2,1));
        json!({"p":p,"cohorts":p+2,"plus_masses":plus.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "minus_masses":minus.iter().map(ToString::to_string).collect::<Vec<_>>(),"first_p_moments_exactly_equal":eq,
            "total_mass":moments(&plus,0).to_string(),"fifo_served_mass":a.0.to_string(),
            "fifo_served_birth_moment_plus":a.1.to_string(),"fifo_served_birth_moment_minus":b.1.to_string()})
    }).collect::<Vec<_>>();
    let ranks = (2..=7usize)
        .map(|j| {
            let a = (0..j)
                .map(|k| {
                    (1..j)
                        .map(|i| Q::int(i128::from(k == i) - i128::from(k == 0)))
                        .collect()
                })
                .collect();
            let r = rank(a);
            let t = rank(vec![vec![Q::int(1); j]]);
            assert_eq!(r, j - 1);
            assert_eq!(t, 1);
            json!({"destinations":j,"rank_destination_flux_on_fixed_mass":r,"rank_total_only":t})
        })
        .collect::<Vec<_>>();
    json!({"moment_witnesses":cases,"rank_lower_bounds":ranks})
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rank_queries_match_independent_sequential() {
        let heads = make_heads();
        let idx = Index::build(&heads);
        let total = heads.iter().map(|h| h.mass).sum();
        for q in queries(total) {
            let a = scan(&heads, q).0;
            assert_eq!(a, idx.query(q, false).0);
            assert_eq!(a, idx.query(q, avx_available()).0);
        }
    }
    #[test]
    fn quota_plateau_and_partial_head() {
        let h = [
            Head {
                mass: 2,
                dest: 0,
                foot: 1,
                birth: 3,
            },
            Head {
                mass: 4,
                dest: 1,
                foot: 2,
                birth: 7,
            },
            Head {
                mass: 2,
                dest: 0,
                foot: 1,
                birth: 9,
            },
        ];
        let i = Index::build(&h);
        for q in [
            Quota {
                horizon: 9,
                limits: [2, 4, 9, 7],
            },
            Quota {
                horizon: 9,
                limits: [2, 4, 9, 8],
            },
            Quota {
                horizon: 0,
                limits: [2, 4, 9, 8],
            },
            Quota {
                horizon: 9,
                limits: [0, 4, 9, 8],
            },
            Quota {
                horizon: 9,
                limits: [u64::MAX; 4],
            },
        ] {
            assert_eq!(i.query(q, avx_available()).0, scan(&h, q).0);
        }
    }
    #[test]
    fn explicit_marked_stream_is_reconstructible() {
        let x = stream_check();
        assert_eq!(x["full_stream_materialization_lower_bound"], 32768);
        assert!(x["all_marked_event_fields_equal"].as_bool().unwrap());
    }
    #[test]
    fn finite_moment_witnesses() {
        assert_eq!(
            witnesses()["moment_witnesses"].as_array().unwrap().len(),
            11
        );
    }
}
