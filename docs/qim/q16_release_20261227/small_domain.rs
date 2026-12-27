//! Independent reference for *complete*, small, binary J01 outcome tables.
//! It does not check physical legality, coverage of the causal domain or production evidence.
use std::{env, fs};
type Res<T> = Result<T, String>;
#[derive(Debug, PartialEq)]
struct Answers {
    breaking: Vec<usize>,
    preventing: Vec<usize>,
    sufficient: Vec<usize>,
}
fn best(mut masks: Vec<usize>) -> Vec<usize> {
    if let Some(n) = masks.iter().map(|x| x.count_ones()).min() {
        masks.retain(|x| x.count_ones() == n)
    }
    masks
}
fn solve(bits: usize, body: &str) -> Res<Answers> {
    if !(1..=20).contains(&bits) {
        return Err(
            "reference size only 1..20; use exact production verifier outside this range".into(),
        );
    }
    let n = 1usize << bits;
    let mut seen = vec![false; n];
    let mut hit = vec![false; n];
    let mut prevent = vec![false; n];
    let mut lines = body.lines();
    if lines.next() != Some("mask\tP\tprevention_proved") {
        return Err("bad header".into());
    }
    for l in lines {
        let f: Vec<_> = l.split('\t').collect();
        if f.len() != 3 {
            return Err("bad columns".into());
        }
        let i: usize = f[0].parse().map_err(|_| "invalid mask")?;
        if i >= n || i.to_string() != f[0] || seen[i] {
            return Err("range or duplicate".into());
        }
        seen[i] = true;
        match (f[1], f[2]) {
            ("1", "0") => (),
            ("0", "0") => hit[i] = true,
            ("0", "1") => {
                hit[i] = true;
                prevent[i] = true;
            }
            _ => return Err("unknown or contradictory outcome".into()),
        }
    }
    if !seen.iter().all(|x| *x) || hit[0] {
        return Err("incomplete or missing factual trap".into());
    }
    let breaking = best((0..n).filter(|&i| hit[i]).collect());
    let preventing = best((0..n).filter(|&i| prevent[i]).collect());
    if breaking.is_empty() || preventing.is_empty() {
        return Err("no witness of intervention or prevention".into());
    }
    // After b sweeps hit[S] means a breaking mask was found by deleting
    // some of the first b bits from S. This does not assume monotonicity of P.
    for b in 0..bits {
        let k = 1 << b;
        for s in 0..n {
            if s & k != 0 && hit[s ^ k] {
                hit[s] = true;
            }
        }
    }
    let sufficient = best((0..n).filter(|&s| !hit[(n - 1) ^ s]).collect());
    Ok(Answers {
        breaking,
        preventing,
        sufficient,
    })
}
fn main() {
    let a: Vec<_> = env::args().collect();
    let r = (|| -> Res<_> {
        if a.len() != 3 {
            return Err("usage: small_domain N table.tsv".into());
        }
        let b = a[1].parse().map_err(|_| "invalid N")?;
        let raw = fs::read_to_string(&a[2]).map_err(|e| e.to_string())?;
        solve(b, &raw)
    })();
    match r {
        Ok(ans) => println!("table_only=true {ans:?}"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const TABLE:&str="mask\tP\tprevention_proved\n0\t1\t0\n1\t0\t0\n2\t1\t0\n3\t1\t0\n4\t1\t0\n5\t1\t0\n6\t0\t1\n7\t1\t0\n";
    #[test]
    fn nonmonotone() {
        assert_eq!(
            solve(3, TABLE).unwrap(),
            Answers {
                breaking: vec![1],
                preventing: vec![6],
                sufficient: vec![3, 5]
            }
        );
    }
    #[test]
    fn reject() {
        for bad in [
            TABLE.replace("7\t1\t0\n", ""),
            TABLE.replace("7\t", "6\t"),
            TABLE.replace("7\t1", "7\t?"),
            TABLE.replace("7\t1\t0", "7\t1\t1"),
            TABLE.replace("0\t1\t0", "0\t0\t0"),
            TABLE.replace("6\t0\t1", "6\t0\t0"),
        ] {
            assert!(solve(3, &bad).is_err())
        }
    }
    #[test]
    fn brute_force_all_three_bit_outcomes() {
        for bits in 1u32..128 {
            let f: Vec<usize> = (1..8).filter(|j| bits & (1 << (*j - 1)) != 0).collect();
            let mut rows = String::from("mask\tP\tprevention_proved\n");
            for d in 0..8 {
                rows += &format!(
                    "{d}\t{}\t{}\n",
                    u8::from(!f.contains(&d)),
                    u8::from(f.contains(&d))
                );
            }
            let got = solve(3, &rows).unwrap();
            let mut expected = vec![];
            for sz in 0..=3 {
                expected = (0usize..8)
                    .filter(|k| k.count_ones() == sz && f.iter().all(|d| k & d != 0))
                    .collect();
                if !expected.is_empty() {
                    break;
                }
            }
            assert_eq!(expected, got.sufficient);
        }
    }
}
