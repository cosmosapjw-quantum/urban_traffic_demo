#[path = "e8_stage_audit/census.rs"]
mod census;
#[path = "e8_stage_audit/coupled.rs"]
mod coupled;
#[path = "e8_stage_audit/junction.rs"]
mod junction;
// Native exact port of tools/research/check_v03_retirement_observers_20261127.py.
use rayon::prelude::*;
use serde_json::{json, Value};
use std::{
    cmp::Ordering,
    collections::BTreeMap,
    ops::{Add, Div, Mul, Sub},
};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Q(i128, i128);
fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.abs()
}
impl Q {
    fn new(n: i128, d: i128) -> Self {
        assert!(d > 0);
        let g = gcd(n, d);
        Self(n / g, d / g)
    }
    fn int(n: i128) -> Self {
        Self(n, 1)
    }
    fn abs(self) -> Self {
        Self(self.0.abs(), self.1)
    }
    fn ceil(self) -> i128 {
        self.0.div_euclid(self.1) + i128::from(self.0.rem_euclid(self.1) != 0)
    }
}
fn mul(a: i128, b: i128) -> i128 {
    a.checked_mul(b).expect("bounded rational product")
}
impl Add for Q {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Self::new(
            mul(self.0, r.1).checked_add(mul(r.0, self.1)).unwrap(),
            mul(self.1, r.1),
        )
    }
}
impl Sub for Q {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        self + Self(r.0.checked_neg().unwrap(), r.1)
    }
}
impl Mul for Q {
    type Output = Self;
    fn mul(self, r: Self) -> Self {
        Self::new(mul(self.0, r.0), mul(self.1, r.1))
    }
}
impl Div for Q {
    type Output = Self;
    fn div(self, r: Self) -> Self {
        assert!(r.0 > 0);
        Self::new(mul(self.0, r.1), mul(self.1, r.0))
    }
}
impl Ord for Q {
    fn cmp(&self, r: &Self) -> Ordering {
        mul(self.0, r.1).cmp(&mul(r.0, self.1))
    }
}
impl PartialOrd for Q {
    fn partial_cmp(&self, r: &Self) -> Option<Ordering> {
        Some(self.cmp(r))
    }
}
const Z: Q = Q(0, 1);
const ONE: Q = Q(1, 1);
type Atom = [Q; 3]; // birth, ready, mass
const ATOMS: [[i128; 2]; 14] = [
    [0, 0],
    [0, 1],
    [1, 2],
    [2, 2],
    [0, 3],
    [1, 4],
    [3, 4],
    [4, 4],
    [0, 5],
    [1, 7],
    [2, 8],
    [3, 9],
    [4, 11],
    [4, 12],
];
fn key(r: Q) -> i128 {
    if r <= Z {
        0
    } else if r <= Q::int(2) {
        1
    } else {
        1 + ((r - Q::int(2)) / Q::int(2)).ceil()
    }
}
fn clock(r: Q) -> Q {
    if key(r) <= 1 {
        r.max(Z)
    } else {
        r
    }
}
fn group(raw: &[Atom], clocked: bool) -> BTreeMap<i128, [Q; 3]> {
    let mut cells = BTreeMap::new();
    for &[b, r, m] in raw {
        let c = cells.entry(key(r)).or_insert([Z; 3]);
        c[0] = c[0] + m;
        c[1] = c[1] + m * b;
        c[2] = c[2] + m * if clocked { clock(r) } else { r };
    }
    cells
}
fn project(raw: &[Atom]) -> Vec<Atom> {
    group(raw, false)
        .values()
        .map(|&[m, b, r]| [b / m, r / m, m])
        .collect()
}
fn releases(raw: &[Atom], dwell: Q, start: Q) -> [Q; 9] {
    let mut out = [Z; 9];
    let mut x = Z;
    for (i, u) in (0..=16).step_by(2).enumerate() {
        let u = Q::int(u);
        let profile = ((u - start) / Q::int(4)).clamp(Z, ONE);
        let e = raw
            .iter()
            .filter(|a| clock(a[1]) + dwell <= u)
            .fold(Z, |s, a| s + a[2]);
        x = x.max(profile.min(e));
        out[i] = x;
    }
    out
}
fn total(raw: &[Atom]) -> [Q; 2] {
    raw.iter()
        .fold([Z; 2], |[m, b], a| [m + a[2], b + a[2] * clock(a[1])])
}
fn case(i: usize) -> [u64; 4] {
    let mut counts = [0u64; 4];
    for j in i..14 {
        for k in j..14 {
            for bits in 0..8u8 {
                let raw: [Atom; 3] = std::array::from_fn(|p| {
                    let [b, r] = ATOMS[[i, j, k][p]];
                    [
                        Q::new(b, 2),
                        Q::new(r, 2),
                        Q::new(if bits & (1 << p) == 0 { 1 } else { 3 }, 4),
                    ]
                });
                let reduced = project(&raw);
                assert_eq!(group(&raw, true), group(&reduced, true));
                counts[0] += 1;
                let rmax = raw.iter().map(|a| a[1]).max().unwrap();
                for (d, o) in [(Z, Z), (ONE, ONE), (Q::new(5, 2), Z)] {
                    let start = Q::int(2).max(rmax) + d + o;
                    assert_eq!(releases(&raw, d, start), releases(&reduced, d, start));
                    counts[1] += 1;
                }
                assert_eq!(total(&raw), total(&reduced));
                counts[2] += 1;
                for k in group(&raw, true).keys() {
                    let cell = raw.iter().filter(|a| key(a[1]) == *k).collect::<Vec<_>>();
                    let m = cell.iter().fold(Z, |s, a| s + a[2]);
                    let avg = cell.iter().fold(Z, |s, a| s + a[2] * clock(a[1])) / m;
                    let width = cell.iter().map(|a| clock(a[1])).max().unwrap()
                        - cell.iter().map(|a| clock(a[1])).min().unwrap();
                    let error = cell
                        .iter()
                        .fold(Z, |s, a| s + a[2] * (clock(a[1]) - avg).abs());
                    assert!(error <= m * width / Q::int(2));
                    counts[3] += 1;
                }
            }
        }
    }
    counts
}
fn oracle(workers: usize) -> Value {
    assert!([1, 4].contains(&workers));
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(workers)
        .build()
        .unwrap();
    let parts = pool.install(|| (0..14usize).into_par_iter().map(case).collect::<Vec<_>>());
    let counts = parts.iter().fold([0u64; 4], |mut s, x| {
        for j in 0..4 {
            s[j] = s[j].checked_add(x[j]).unwrap()
        }
        s
    });
    let raw = [
        [Z, Q::new(1, 2), Q::new(1, 2)],
        [Z, Q::new(3, 2), Q::new(1, 2)],
    ];
    let query = |xs: &[Atom]| {
        xs.iter()
            .filter(|a| clock(a[1]) + ONE <= Q::int(2))
            .fold(Z, |s, a| s + a[2])
    };
    assert_eq!(query(&raw), Q::new(1, 2));
    assert_eq!(query(&project(&raw)), ONE);
    json!({"status":"PASS_EXACT_FINITE_ASSERTIONS","positive_atoms":ATOMS.len(),"three_atom_mass_cases":counts[0],
      "hidden_release_sequence_cases":counts[1],"streaming_moment_cases":counts[2],"lipschitz_cells":counts[3],
      "unprotected_query_counterexample":{"raw":"1/2","centroid":"1"},
      "scope":"rational finite test with dt=2, eps=0; proof in research note, not binary64 or full-city proof"})
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a = std::env::args().collect::<Vec<_>>();
    let out = match a.as_slice() {
        [_, m, w] if m == "oracle" => oracle(w.parse()?),
        [_, m] if m == "junction-witness" => junction::witnesses(),
        [_, m] if m == "junction-stream" => junction::stream_check(),
        [_, m, w] if m == "coupled-static" => coupled::static_oracle(w.parse()?),
        [_, m] if m == "coupled-input" => coupled::input(),
        [_, m, mode, size, w] if m == "coupled-rank" => coupled::run(mode,size,w.parse()?)?,
        [_, m, mode, size, w] if m == "coupled-cert" => coupled::cert_run(mode,size,w.parse()?)?,
        [_, m, mode, w] if m == "junction-rank" => junction::rank_run(mode,w.parse()?)?,
        [_, m, p, w] if m == "census" => census::run(p,w.parse()?)?,
        [_, m, mode] if m == "stage" => _metroflow_rust::e8_stage_probe(mode)?,
        _ => {
            return Err(
                "usage: metroflow-e8-stage-audit oracle 1|4 OR stage wide|packed|avx|dict|dict-avx OR census CHECKPOINT 1|4 OR junction-witness OR junction-stream OR junction-rank scan|prefix|prefix-avx 1|4 OR coupled-static 1|4 OR coupled-input OR coupled-rank MODE small|large 1|4 OR coupled-cert baseline|certificate small|varied 1|4".into(),
            )
        }
    };
    println!("{}", serde_json::to_string_pretty(&out)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rational_grid_contract() {
        assert_eq!(key(Q::new(5, 2)), 2);
        assert_eq!(key(Q::int(4)), 2);
        assert_eq!(key(Q::new(9, 2)), 3);
        assert_eq!(Q::new(8, 12), Q::new(2, 3));
    }
    #[test]
    fn all_cases_match_registered_counts() {
        let x = oracle(1);
        assert_eq!(x["three_atom_mass_cases"], 4480);
        assert_eq!(x["hidden_release_sequence_cases"], 13440);
        assert_eq!(x["lipschitz_cells"], 9032);
        assert_eq!(x, oracle(4));
    }
}
