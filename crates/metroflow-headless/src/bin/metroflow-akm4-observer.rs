use flate2::read::MultiGzDecoder;
use num_rational::Ratio;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
};

const T: u64 = 1 << 24;
const H: u64 = 600 * T;
type R<T> = Result<T, String>;
type Q = Ratio<u128>;
#[derive(Deserialize)]
struct Owner {
    id: u64,
    front: Option<u64>,
    clear: Option<u64>,
    done: Option<u64>,
}
impl Owner {
    fn events(&self) -> [Option<u64>; 3] {
        [self.front, self.clear, self.done]
    }
}
#[derive(Deserialize)]
struct Run {
    case: String,
    method: String,
    den: u64,
    source: u64,
    source_rank: u64,
    owners: Vec<Owner>,
    rank_curve: Vec<[u64; 5]>,
}
#[derive(Deserialize)]
struct Pair {
    case: String,
    method: String,
    den: u64,
    reference_method: String,
    reference_den: u64,
    cdf_sup_front_clear_sink: [f64; 3],
    cdf_pass: bool,
    raw_rank_flux_sup: [f64; 2],
    raw_rank_flux_pass: bool,
}
#[derive(Deserialize)]
struct Matrix {
    schema: String,
    microticks_per_s: u64,
    release_accepted: bool,
    runs: Vec<Run>,
    adjacent_event_refinements: Vec<Pair>,
    comparison_to_ordered_rk4: Vec<Pair>,
}
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Event {
    peak: u64,
    unsigned_peak: u64,
    area_count_ticks: u128,
    unsigned_area_count_ticks: u128,
    violation_ticks: u64,
    endpoint_gap: u64,
}
fn events(a: &[Option<u64>], b: &[Option<u64>], h: u64) -> R<Event> {
    if a.len() != b.len() || a.is_empty() || a.len() > i64::MAX as usize || h == u64::MAX {
        return Err("invalid event domain".into());
    }
    let mut delta = BTreeMap::<u64, (i64, i64)>::new();
    delta.insert(0, (0, 0));
    delta.insert(h, (0, 0));
    for (&x, &y) in a.iter().zip(b) {
        if x.is_some_and(|v| v > h) || y.is_some_and(|v| v > h) {
            return Err("event out of horizon".into());
        }
        let x = x.unwrap_or(h + 1);
        let y = y.unwrap_or(h + 1);
        if x == y {
            continue;
        }
        let (lo, hi, s) = if x < y { (x, y, 1) } else { (y, x, -1) };
        for (t, ds, du) in [(lo, s, 1), (hi, -s, -1)] {
            if t <= h {
                let z = delta.entry(t).or_default();
                z.0 += ds;
                z.1 += du;
            }
        }
    }
    let mut e = Event {
        peak: 0,
        unsigned_peak: 0,
        area_count_ticks: 0,
        unsigned_area_count_ticks: 0,
        violation_ticks: 0,
        endpoint_gap: 0,
    };
    let (mut signed, mut unsigned) = (0i64, 0i64);
    let mut last = 0;
    for (t, (s, u)) in delta {
        let dt = t - last;
        e.area_count_ticks += signed.unsigned_abs() as u128 * dt as u128;
        e.unsigned_area_count_ticks += unsigned as u128 * dt as u128;
        if 1000 * signed.unsigned_abs() as u128 > a.len() as u128 {
            e.violation_ticks += dt
        }
        signed += s;
        unsigned += u;
        if unsigned < 0 || signed.unsigned_abs() > unsigned as u64 {
            return Err("invalid signed sweep".into());
        }
        e.peak = e.peak.max(signed.unsigned_abs());
        e.unsigned_peak = e.unsigned_peak.max(unsigned as u64);
        last = t;
    }
    e.endpoint_gap = signed.unsigned_abs();
    Ok(e)
}
type Curve = Vec<(u64, [u64; 2])>;
fn curve(rows: &[[u64; 5]], q: u64, h: u64) -> R<Curve> {
    if q == 0 || q > 1 << 48 || h > H || rows.first() != Some(&[0; 5]) {
        return Err("invalid rank domain".into());
    }
    let mut out = Vec::with_capacity(rows.len() + 1);
    let mut prev = [0; 5];
    for (i, &r) in rows.iter().enumerate() {
        if r[0] > h || (i > 0 && r[0] <= prev[0]) || (1..5).any(|j| r[j] < prev[j] || r[j] > q) {
            return Err("invalid monotone rank curve".into());
        }
        let z = [r[1] + r[2], r[3] + r[4]];
        if z[0] > q || z[1] > q {
            return Err("rank exceeds source".into());
        }
        out.push((r[0], z));
        prev = r;
    }
    if prev[0] < h {
        out.push((h, out.last().unwrap().1))
    }
    Ok(out)
}
fn bounds(c: &Curve, i: usize, t: u64, k: usize, open: bool) -> (u64, u64) {
    let l = c[i].1[k];
    let r = c.get(i + 1).map_or(l, |x| x.1[k]);
    if !open && c[i].0 == t {
        (l, l)
    } else {
        (l, r)
    }
}
fn linear(c: &Curve, i: usize, t: u64, k: usize) -> Q {
    let (a, x) = c[i];
    if a == t || i + 1 == c.len() {
        return Q::from_integer(x[k] as u128);
    }
    let (b, y) = c[i + 1];
    Q::new(
        x[k] as u128 * (b - t) as u128 + y[k] as u128 * (t - a) as u128,
        (b - a) as u128,
    )
}
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Rank {
    raw_peak: u64,
    raw_area_rank_ticks: u128,
    raw_violation_ticks: u64,
    monotone_lower_peak: u64,
    monotone_upper_peak: u64,
    linear_peak_num: String,
    linear_peak_den: String,
    linear_pass: bool,
}
fn rank(a: &Curve, b: &Curve, q: u64, h: u64) -> [Rank; 2] {
    let mut peak = [0; 2];
    let mut area = [0u128; 2];
    let mut bad = [0; 2];
    let mut lower = [0; 2];
    let mut upper = [0; 2];
    let mut lp = [Q::from_integer(0), Q::from_integer(0)];
    let (mut i, mut j, mut t) = (0, 0, 0);
    loop {
        let next = a
            .get(i + 1)
            .map_or(h, |x| x.0)
            .min(b.get(j + 1).map_or(h, |x| x.0));
        for k in 0..2 {
            let gap = a[i].1[k].abs_diff(b[j].1[k]);
            peak[k] = peak[k].max(gap);
            area[k] += gap as u128 * (next - t) as u128;
            if gap as u128 * 1000 > q as u128 {
                bad[k] += next - t
            }
            for open in [false, true] {
                if open && next == t {
                    continue;
                }
                let (al, au) = bounds(a, i, t, k, open);
                let (bl, bu) = bounds(b, j, t, k, open);
                lower[k] = lower[k].max(al.saturating_sub(bu).max(bl.saturating_sub(au)));
                upper[k] = upper[k].max(au.saturating_sub(bl).max(bu.saturating_sub(al)));
            }
            let x = linear(a, i, t, k);
            let y = linear(b, j, t, k);
            let z = if x >= y { x - y } else { y - x };
            if z > lp[k] {
                lp[k] = z
            }
        }
        if t == h {
            break;
        }
        t = next;
        if a.get(i + 1).is_some_and(|x| x.0 == t) {
            i += 1
        }
        if b.get(j + 1).is_some_and(|x| x.0 == t) {
            j += 1
        }
    }
    std::array::from_fn(|k| Rank {
        raw_peak: peak[k],
        raw_area_rank_ticks: area[k],
        raw_violation_ticks: bad[k],
        monotone_lower_peak: lower[k],
        monotone_upper_peak: upper[k],
        linear_peak_num: lp[k].numer().to_string(),
        linear_peak_den: lp[k].denom().to_string(),
        linear_pass: lp[k] <= Q::new(q as u128, 1000),
    })
}
#[derive(Serialize)]
struct Observation {
    case: String,
    method: String,
    den: u64,
    reference_method: String,
    reference_den: u64,
    source: u64,
    source_rank: u64,
    cdf: [Event; 3],
    rank: [Rank; 2],
    cdf_pass: bool,
    raw_rank_flux_pass: bool,
}
fn compare(p: &Pair, a: &Run, b: &Run) -> R<Observation> {
    if a.source != b.source
        || a.source_rank != b.source_rank
        || a.source == 0
        || a.owners.len() as u64 != a.source
        || b.owners.len() != a.owners.len()
    {
        return Err("source mismatch".into());
    }
    let x: BTreeMap<_, _> = a.owners.iter().map(|o| (o.id, o.events())).collect();
    let y: BTreeMap<_, _> = b.owners.iter().map(|o| (o.id, o.events())).collect();
    if x.len() != a.owners.len() || x.keys().ne(y.keys()) {
        return Err("owner mismatch".into());
    }
    let ev: Vec<_> = (0..3)
        .map(|k| {
            events(
                &x.values().map(|v| v[k]).collect::<Vec<_>>(),
                &y.values().map(|v| v[k]).collect::<Vec<_>>(),
                H,
            )
        })
        .collect::<R<_>>()?;
    let cdf: [Event; 3] = ev.try_into().map_err(|_| "event shape")?;
    let r = rank(
        &curve(&a.rank_curve, a.source_rank, H)?,
        &curve(&b.rank_curve, b.source_rank, H)?,
        a.source_rank,
        H,
    );
    // The frozen E1 gate tests sink completion only; front and clear are diagnostics.
    let cp = cdf[2].peak as u128 * 1000 <= a.source as u128;
    let rp = r
        .iter()
        .all(|v| v.raw_peak as u128 * 1000 <= a.source_rank as u128);
    let close = |x: f64, y: f64| (x - y).abs() <= 1e-12;
    if cp != p.cdf_pass
        || rp != p.raw_rank_flux_pass
        || (0..3).any(|k| {
            !close(
                cdf[k].peak as f64 / a.source as f64,
                p.cdf_sup_front_clear_sink[k],
            )
        })
        || (0..2).any(|k| {
            !close(
                r[k].raw_peak as f64 / a.source_rank as f64,
                p.raw_rank_flux_sup[k],
            )
        })
    {
        return Err(format!(
            "frozen raw mismatch {} {} {}",
            p.case, p.method, p.den
        ));
    }
    Ok(Observation {
        case: p.case.clone(),
        method: p.method.clone(),
        den: p.den,
        reference_method: p.reference_method.clone(),
        reference_den: p.reference_den,
        source: a.source,
        source_rank: a.source_rank,
        cdf,
        rank: r,
        cdf_pass: cp,
        raw_rank_flux_pass: rp,
    })
}
fn load(path: &str) -> R<Vec<Observation>> {
    let mut raw = Vec::new();
    MultiGzDecoder::new(File::open(path).map_err(|e| e.to_string())?)
        .take((1 << 30) + 1)
        .read_to_end(&mut raw)
        .map_err(|e| e.to_string())?;
    if raw.len() > 1 << 30 {
        return Err("decompressed input too large".into());
    }
    let m: Matrix = serde_json::from_slice(&raw).map_err(|e| e.to_string())?;
    if m.schema != "akm4-footprint-midpoint-event-v0"
        || m.microticks_per_s != T
        || m.release_accepted
        || m.runs.len() != 48
        || m.adjacent_event_refinements.len() != 12
        || m.comparison_to_ordered_rk4.len() != 60
    {
        return Err("unexpected frozen matrix".into());
    }
    let mut ix = BTreeMap::new();
    for r in &m.runs {
        if ix
            .insert((r.case.as_str(), r.method.as_str(), r.den), r)
            .is_some()
        {
            return Err("duplicate run".into());
        }
    }
    let p: Vec<_> = m
        .adjacent_event_refinements
        .iter()
        .chain(
            m.comparison_to_ordered_rk4
                .iter()
                .filter(|p| p.method == "event"),
        )
        .collect();
    let mut ids = BTreeSet::new();
    for z in &p {
        if !ids.insert((
            &z.case,
            &z.method,
            z.den,
            &z.reference_method,
            z.reference_den,
        )) {
            return Err("duplicate pair".into());
        }
    }
    if p.len() != 36 {
        return Err("pair count".into());
    }
    p.par_iter()
        .map(|z| {
            let a = ix
                .get(&(z.case.as_str(), z.method.as_str(), z.den))
                .ok_or("missing run")?;
            let b = ix
                .get(&(
                    z.case.as_str(),
                    z.reference_method.as_str(),
                    z.reference_den,
                ))
                .ok_or("missing reference")?;
            compare(z, a, b)
        })
        .collect()
}
fn graph(mask: u16) -> R<u64> {
    let mut adj = [0u8; 4];
    let mut k = 0;
    for (i, row) in adj.iter_mut().enumerate() {
        for j in 0..4 {
            if i != j {
                if mask & (1 << k) != 0 {
                    *row |= 1 << j
                }
                k += 1
            }
        }
    }
    let mut closure = std::array::from_fn::<_, 4, _>(|i| adj[i] | 1 << i);
    for k in 0..4 {
        for i in 0..4 {
            if closure[i] & (1 << k) != 0 {
                closure[i] |= closure[k]
            }
        }
    }
    let mut count = 0;
    for i in 0..4 {
        let mut seen = 1u8 << i;
        let mut queue = [0usize; 4];
        queue[0] = i;
        let (mut head, mut tail) = (0, 1);
        let mut pred = [usize::MAX; 4];
        while head < tail {
            let x = queue[head];
            head += 1;
            for y in 0..4 {
                if adj[x] & (1 << y) != 0 && seen & (1 << y) == 0 {
                    seen |= 1 << y;
                    pred[y] = x;
                    queue[tail] = y;
                    tail += 1
                }
            }
        }
        if seen != closure[i] {
            return Err("closure mismatch".into());
        }
        for j in 0..4 {
            if i != j && seen & (1 << j) != 0 {
                let (mut v, mut visited) = (j, 0u8);
                while v != i {
                    if visited & (1 << v) != 0 || pred[v] >= 4 || adj[pred[v]] & (1 << v) == 0 {
                        return Err("invalid predecessor witness".into());
                    }
                    visited |= 1 << v;
                    v = pred[v]
                }
                count += 1
            }
        }
        for j in 0..4 {
            if closure[i] & (1 << j) != 0 && closure[j] & !closure[i] != 0 {
                return Err("transitivity".into());
            }
        }
    }
    Ok(count)
}
#[derive(Debug, PartialEq, Eq, Serialize)]
struct Exact {
    directed_graphs: u64,
    reachable_pairs: u64,
    alignment_cases: u64,
    mode_partitions: u64,
    factorial_cases: u64,
}
fn exact() -> R<Exact> {
    let counts = (0u16..4096)
        .into_par_iter()
        .map(graph)
        .collect::<R<Vec<_>>>()?;
    for l in 1..=100000u64 {
        let big = 5 * l.div_ceil(5);
        if big - l >= 5 || 1920 * big != 800 * (4 * big / 5 + 8 * big / 5) {
            return Err("alignment".into());
        }
    }
    for x in [1000, 100000] {
        for p in [60, 50] {
            let a = x * p / 100;
            if a * 60 / 100 + a * 25 / 100 + a * 15 / 100 != a || 2 * a + 2 * (x - a) != 2 * x {
                return Err("partition".into());
            }
        }
    }
    for a in -5..=5 {
        for b in -5..=5 {
            for c in -5..=5 {
                for d in -5..=5 {
                    if (a - b) - (c - d) != a - b - c + d {
                        return Err("factorial".into());
                    }
                }
            }
        }
    }
    Ok(Exact {
        directed_graphs: counts.len() as u64,
        reachable_pairs: counts.iter().sum(),
        alignment_cases: 100000,
        mode_partitions: 4,
        factorial_cases: 14641,
    })
}
fn run() -> R<()> {
    let a: Vec<_> = std::env::args().collect();
    let (mode, path, n) = match a.as_slice() {
        [_, m, p, n] if m == "observer" => (m, Some(p), n),
        [_, m, n] if m == "exact-e7" => (m, None, n),
        _ => {
            return Err(
                "usage: metroflow-akm4-observer observer MATRIX.gz THREADS | exact-e7 THREADS"
                    .into(),
            )
        }
    };
    let n: usize = n.parse().map_err(|_| "threads")?;
    if n == 0 || n > 64 {
        return Err("threads 1..64".into());
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build()
        .map_err(|e| e.to_string())?;
    let result = if mode == "observer" {
        serde_json::to_string(&pool.install(|| load(path.unwrap()))?).map_err(|e| e.to_string())?
    } else {
        serde_json::to_string(&pool.install(exact)?).map_err(|e| e.to_string())?
    };
    println!("{result}");
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_cancel() {
        let e = events(&[Some(1), Some(2)], &[Some(2), Some(1)], 3).unwrap();
        assert_eq!(
            (
                e.peak,
                e.unsigned_peak,
                e.area_count_ticks,
                e.unsigned_area_count_ticks
            ),
            (0, 2, 0, 2)
        )
    }
    #[test]
    fn endpoint() {
        let e = events(&[Some(3)], &[None], 3).unwrap();
        assert_eq!(
            (
                e.peak,
                e.area_count_ticks,
                e.violation_ticks,
                e.endpoint_gap
            ),
            (1, 0, 0, 1)
        )
    }
    #[test]
    fn tick() {
        let e = events(&[Some(1)], &[Some(2)], 3).unwrap();
        assert_eq!((e.peak, e.area_count_ticks, e.violation_ticks), (1, 1, 1))
    }
    #[test]
    fn asynchronous() {
        let a = curve(&[[0; 5], [2, 2, 0, 0, 0]], 2, 2).unwrap();
        let b = curve(&[[0; 5], [1, 1, 0, 0, 0], [2, 2, 0, 0, 0]], 2, 2).unwrap();
        let r = rank(&a, &b, 2, 2);
        assert_eq!(
            (
                r[0].raw_peak,
                r[0].monotone_lower_peak,
                r[0].linear_peak_num.as_str()
            ),
            (1, 0, "0")
        )
    }
    #[test]
    fn simultaneous() {
        let a = curve(&[[0; 5], [1, 1, 0, 0, 0]], 2, 2).unwrap();
        let b = curve(&[[0; 5], [1, 0, 0, 0, 0]], 2, 2).unwrap();
        assert_eq!(rank(&a, &b, 2, 2)[0].monotone_lower_peak, 1)
    }
    #[test]
    fn reject() {
        assert!(curve(&[[0; 5], [1, 3, 0, 0, 0]], 2, 2).is_err());
        assert!(curve(&[[0; 5], [0; 5]], 2, 2).is_err());
        assert!(events(&[Some(4)], &[None], 3).is_err())
    }
    #[test]
    fn graph_parity() {
        let a = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap()
            .install(exact)
            .unwrap();
        let b = rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build()
            .unwrap()
            .install(exact)
            .unwrap();
        assert_eq!(a, b);
        assert_eq!(a.reachable_pairs, 36864);
        assert_eq!(a.directed_graphs, 4096)
    }
}
