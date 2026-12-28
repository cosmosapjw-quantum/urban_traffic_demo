//! Two finite p32 controls. No city, time step or FIFO claims.
fn trapped(paths: &[u16]) -> u16 {
    let mut waiting = (1u16 << paths.len()) - 1;
    loop {
        let mut next = waiting;
        for (i, targets) in paths.iter().enumerate() {
            if targets & !waiting != 0 {
                next &= !(1u16 << i);
            }
        }
        if next == waiting {
            return waiting;
        }
        waiting = next;
    }
}
fn enumerate(p: &[u16]) -> u16 {
    let mut total = 0;
    for subset in 1u16..(1u16 << p.len()) {
        if (0..p.len()).all(|j| subset >> j & 1 == 0 || p[j] | subset == subset) {
            total |= subset;
        }
    }
    total
}
fn ring(size: usize) -> usize {
    let mut wrong = 0;
    let exit = 1u16 << size;
    for open in 0u16..exit {
        let graph: Vec<_> = (0..size)
            .map(|i| (1 << ((i + 1) % size)) | (if open >> i & 1 == 1 { exit } else { 0 }))
            .collect();
        let mask = trapped(&graph);
        assert_eq!(mask, enumerate(&graph));
        assert_eq!(mask, if open == 0 { exit - 1 } else { 0 });
        if mask != exit - 1 {
            wrong += 1
        }
    }
    wrong
}
fn four() -> (usize, Vec<String>) {
    let mut bad = vec![];
    for blocked in 0u16..64 {
        // a,b,c,f suppress exits at A,B,C,D. d,e suppress B->C and C->D.
        let mut p = [2, 1, 1, 1];
        for (bit, i, dest) in [
            (0, 0, 16),
            (1, 1, 16),
            (2, 2, 16),
            (5, 3, 16),
            (3, 1, 4),
            (4, 2, 8),
        ] {
            if blocked & (1 << bit) == 0 {
                p[i] |= dest;
            }
        }
        let mask = trapped(&p);
        assert_eq!(mask, enumerate(&p));
        if mask & 1 != 0 {
            bad.push(blocked);
        }
    }
    let mut sets: Vec<String> = bad
        .iter()
        .filter(|&&b| !bad.iter().any(|&x| x != b && x & b == x))
        .map(|b| {
            "abcdef"
                .chars()
                .enumerate()
                .filter_map(|(i, c)| (b >> i & 1 == 1).then_some(c))
                .collect()
        })
        .collect();
    sets.sort();
    (bad.len(), sets)
}
fn main() {
    for (phase, n, expected) in [("attack", 8, 255), ("validation", 7, 127)] {
        let misses = ring(n);
        assert_eq!(misses, expected);
        println!(
            "synthetic_only {phase} size={n} cases={} cycle_only_errors={misses} disagreement=0",
            1usize << n
        );
    }
    let (num, sets) = four();
    assert_eq!(num, 11);
    assert_eq!(sets, ["abce", "abcf", "abd"]);
    println!("synthetic_only four_cells=64 trapped={num} inclusion_minimal={sets:?} minimum=abd");
}
#[test]
fn all_ring_sizes() {
    for n in 3..=8 {
        assert_eq!(ring(n), (1 << n) - 1);
    }
}
#[test]
fn two_controls() {
    main();
}
