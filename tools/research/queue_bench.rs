//! Single-thread synthetic queue diagnostics benchmark. From repository root:
//!   set -eu
//!   d=$(mktemp -d)
//!   q=crates/metroflow-rust/src
//!   export Q08_FILTER="$d/filter.rs"
//!   sed -n '/^fn filter(/,/^}/p' "$q/v1_queue_lock.rs" > "$Q08_FILTER"
//!   rustc --version
//!   sha256sum "$q/v1_queue_lock.rs" "$q/v1_lock_graph.rs" tools/research/queue_bench.rs
//!   rustc --edition 2021 -O -C no-vectorize-loops -C no-vectorize-slp tools/research/queue_bench.rs -o "$d/manual"
//!   "$d/manual" no-autovec
//!   rustc --edition 2021 -O tools/research/queue_bench.rs -o "$d/normal"
//!   "$d/normal" default-O
//! Inputs vary in size. 5432 is the city cell count, not a snapshot of its traffic.
//! Extraction is purely textual. The graph and admission filter are production Rust.
#[path = "../../crates/metroflow-rust/src/v1_lock_graph.rs"]
mod graph;
use graph::{Graph, NONE};
use std::{hint::black_box, time::Instant};
include!(env!("Q08_FILTER"));

const TRIALS: usize = 13;

#[inline(never)]
fn reference(next: &mut [u32], need: &[u16], room: &[u16]) {
    assert_eq!(next.len(), need.len());
    assert_eq!(next.len(), room.len());
    for i in 0..next.len() {
        if need[i] <= room[i] {
            next[i] = NONE
        }
    }
}

#[inline(never)]
fn explicit(next: &mut [u32], need: &[u16], room: &[u16]) {
    filter(next, need, room);
}

fn per_call(mut f: impl FnMut(), batch: usize) -> f64 {
    let t = Instant::now();
    for _ in 0..batch {
        f();
    }
    t.elapsed().as_secs_f64() * 1e9 / batch as f64
}

fn trials(mut a: impl FnMut(), mut b: impl FnMut(), na: usize, nb: usize) -> (f64, f64, f64) {
    let mut x = [0.; TRIALS];
    let mut y = [0.; TRIALS];
    let mut r = [0.; TRIALS];
    a();
    b();
    for k in 0..TRIALS {
        if k % 2 == 0 {
            x[k] = per_call(&mut a, na);
            y[k] = per_call(&mut b, nb);
        } else {
            y[k] = per_call(&mut b, nb);
            x[k] = per_call(&mut a, na);
        }
        r[k] = x[k] / y[k];
    }
    let median = |mut v: [f64; TRIALS]| {
        v.sort_by(f64::total_cmp);
        v[TRIALS / 2]
    };
    (median(x), median(y), median(r))
}

fn row(seed: &mut u64) -> u16 {
    *seed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (*seed >> 48) as u16
}
fn filt(n: usize, full: bool, measure: bool) {
    let mut seed = 0x52b4u64;
    let start: Vec<_> = (0..n).map(|i| ((i + 1) % n) as u32).collect();
    let need: Vec<_> = (0..n)
        .map(|_| {
            let v = row(&mut seed);
            if full {
                v
            } else {
                [0, 5, 5, 5, 5, 5, 10, 12][(v & 7) as usize]
            }
        })
        .collect();
    let room: Vec<_> = (0..n)
        .map(|_| {
            let v = row(&mut seed);
            if full {
                v
            } else {
                v % 13
            }
        })
        .collect();
    let mut left = start.clone();
    let mut right = start.clone();
    reference(&mut left, &need, &room);
    explicit(&mut right, &need, &room);
    assert_eq!(left, right);
    for i in 0..n {
        assert_eq!(left[i], if need[i] > room[i] { start[i] } else { NONE });
    }
    if !measure {
        return;
    }
    let count = left.iter().filter(|&&v| v != NONE).count();
    let batch = 8_000_000 / n;
    let (a, b, r) = trials(
        || {
            left.copy_from_slice(black_box(&start));
            reference(black_box(&mut left), black_box(&need), black_box(&room));
            black_box(&left);
        },
        || {
            right.copy_from_slice(black_box(&start));
            explicit(black_box(&mut right), black_box(&need), black_box(&room));
            black_box(&right);
        },
        batch,
        batch,
    );
    assert_eq!(left, right);
    println!("filter n={n} kept={count} batch={batch} ref_ns={a:.1} production_ns={b:.1} median_paired_ratio={r:.3}");
}

// Jacobi-style greatest fixed point X_0=V, X_(k+1)=preimage(X_k).
// Reuse two arrays. All rows are read even when the first difference is early.
fn peel(next: &[u32], old: &mut Vec<u8>, new: &mut Vec<u8>) -> usize {
    old.fill(1);
    for round in 1..=next.len() + 1 {
        for (slot, &j) in new.iter_mut().zip(next) {
            *slot = if j == NONE { 0 } else { old[j as usize] };
        }
        if new == old {
            return round;
        }
        std::mem::swap(old, new);
    }
    unreachable!()
}

fn graph_trial(n: usize, ring: bool) {
    let mut next: Vec<u32> = (1..=n as u32).collect();
    next[n - 1] = if ring { 0 } else { NONE };
    let mut old = vec![0; n];
    let mut new = vec![0; n];
    let mut g = Graph::default();
    let rounds = peel(&next, &mut old, &mut new);
    g.solve(&next);
    assert_eq!(rounds, if ring { 1 } else { n + 1 });
    assert_eq!(g.cycles.len(), usize::from(ring));
    if ring {
        assert_eq!(g.cycles[0].len(), n);
    }
    for (i, &v) in old.iter().enumerate() {
        assert_eq!(g.locked(i), v != 0);
        assert_eq!(g.locked(i), ring);
    }
    let np = (4_000_000 / (n * rounds)).max(1);
    let ng = (1_000_000 / n).max(1);
    let (a, b, r) = trials(
        || {
            black_box(peel(black_box(&next), &mut old, &mut new));
            black_box(&old);
        },
        || {
            g.solve(black_box(&next));
            black_box(&g);
        },
        np,
        ng,
    );
    for (i, &v) in old.iter().enumerate() {
        assert_eq!(g.locked(i), v != 0);
    }
    let kind = if ring { "ring" } else { "chain" };
    println!("graph kind={kind} n={n} rounds={rounds} peel_batch={np} graph_batch={ng} peel_ns={a:.1} production_ns={b:.1} median_paired_ratio={r:.3}");
}
fn main() {
    let mode = std::env::args().nth(1).expect("supply build label");
    println!("build={mode} arch={} explicit_sse2={} trials={TRIALS} alternating_order single_thread warm_buffers",std::env::consts::ARCH,cfg!(target_arch="x86_64"));
    for n in (0..=33).chain([5432, 5433, 65539]) {
        filt(n, true, false);
    }
    println!("Filter includes same u32 input reset for both. ref is scalar source, compiler vectorization allowed in default-O. Ratio is ref/production.");
    for n in [512, 2048, 5432, 5433] {
        filt(n, false, true);
    }
    println!("Graph ratio is synchronous peel/production. Chain drains at the tail. Ring is already fixed and production additionally extracts cycle IDs.");
    for n in [512, 2048, 5432] {
        graph_trial(n, false);
        graph_trial(n, true);
    }
    println!("All checked masks and graph memberships agree. Synthetic kernel times do not estimate city solver speedup.");
}
