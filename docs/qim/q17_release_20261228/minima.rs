//! Q17 R09/C08/V02. Exhaustive audit of one small, complete binary table.
//! No physical replay, inference of legality, grid matching or release authority.
use std::{
    env, fs,
    io::{self, Write},
};

type Result<T> = std::result::Result<T, String>;
const HEADER: &str = "mask\tP\tprevention_proved";
const NONE: usize = usize::MAX;

#[derive(Debug, PartialEq, Eq)]
struct Row {
    mask: usize,
    // (index of removed member, refuting mask). See MINIMA_KO.md.
    witnesses: Vec<(usize, usize)>,
}
#[derive(Debug)]
struct Answers {
    breaking: Vec<Row>,
    prevention: Vec<Row>,
    sufficient: Vec<Row>,
}

fn parse(bits: usize, table: &str) -> Result<(Vec<bool>, Vec<bool>)> {
    if !(1..=20).contains(&bits) {
        return Err("DOMAIN_SIZE".into());
    }
    let n = 1usize << bits;
    let mut seen = vec![false; n];
    let mut breaks = vec![false; n];
    let mut prevents = vec![false; n];
    let mut lines = table.lines();
    if lines.next() != Some(HEADER) {
        return Err("HEADER".into());
    }
    for s in lines {
        let mut it = s.split('\t');
        let raw = it.next().unwrap_or("");
        let d: usize = raw.parse().map_err(|_| "MASK")?;
        if d >= n || d.to_string() != raw {
            return Err("MASK".into());
        }
        if seen[d] {
            return Err(format!("DUPLICATE {d}"));
        }
        seen[d] = true;
        let (Some(p), Some(e), None) = (it.next(), it.next(), it.next()) else {
            return Err(format!("COLUMNS {d}"));
        };
        match (p, e) {
            ("1", "0") => (),
            ("0", "0") => breaks[d] = true,
            ("0", "1") => {
                breaks[d] = true;
                prevents[d] = true;
            }
            ("1", "1") => return Err(format!("CONTRADICTION {d}")),
            _ => return Err(format!("UNKNOWN {d}")),
        }
    }
    if let Some(d) = seen.iter().position(|&v| !v) {
        return Err(format!("MISSING {d}"));
    }
    if breaks[0] {
        return Err("FACTUAL_TRAP_ABSENT".into());
    }
    if !breaks.contains(&true) {
        return Err("NO_BREAK".into());
    }
    if !prevents.contains(&true) {
        return Err("NO_PREVENTION".into());
    }
    Ok((breaks, prevents))
}

// For every S return the least numeric member D of family with D subset S.
// After bit b, only bits 0..=b can have been removed. No monotonicity assumed.
fn submask(bits: usize, family: &[bool]) -> Vec<usize> {
    let mut h: Vec<_> = family
        .iter()
        .enumerate()
        .map(|(d, &ok)| if ok { d } else { NONE })
        .collect();
    for b in 0..bits {
        let bit = 1usize << b;
        for s in 0..h.len() {
            if s & bit != 0 {
                h[s] = h[s].min(h[s ^ bit]);
            }
        }
    }
    h
}

fn members(bits: usize, m: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..bits).filter_map(move |i| {
        let bit = 1usize << i;
        (m & bit != 0).then_some((i, bit))
    })
}

fn direct(bits: usize, h: &[usize]) -> Vec<Row> {
    // Every proper subset has a smaller numeric mask.
    (0..h.len())
        .filter(|&d| h[d] == d)
        .map(|d| Row {
            mask: d,
            witnesses: members(bits, d).map(|(i, bit)| (i, d ^ bit)).collect(),
        })
        .collect()
}

fn solve(bits: usize, table: &str) -> Result<Answers> {
    let (f, e) = parse(bits, table)?;
    let h = submask(bits, &f);
    let all = h.len() - 1;
    let mut sufficient = vec![];
    'candidates: for k in 0..=all {
        let free = all ^ k;
        if h[free] != NONE {
            continue; // A breaking intervention avoids all fixed rules.
        }
        let mut witnesses = vec![];
        for (i, bit) in members(bits, k) {
            let d = h[free | bit];
            if d == NONE {
                continue 'candidates; // k without bit is already sufficient.
            }
            if !f[d] || (d & k) != bit {
                return Err("BAD_WITNESS".into());
            }
            witnesses.push((i, d));
        }
        sufficient.push(Row { mask: k, witnesses });
    }
    Ok(Answers {
        breaking: direct(bits, &h),
        prevention: direct(bits, &submask(bits, &e)),
        sufficient,
    })
}

fn emit(out: &mut impl Write, ans: &Answers) -> io::Result<()> {
    writeln!(
        out,
        "scope\tfamily\tmask\tsize\tminimum_cardinality\tmember_witnesses"
    )?;
    for (name, rows) in [
        ("breaking", &ans.breaking),
        ("prevention", &ans.prevention),
        ("sufficient", &ans.sufficient),
    ] {
        let best = rows.iter().map(|r| r.mask.count_ones()).min();
        for row in rows {
            let size = row.mask.count_ones();
            let w: Vec<_> = row
                .witnesses
                .iter()
                .map(|(i, d)| format!("{i}={d}"))
                .collect();
            writeln!(
                out,
                "table_only\t{name}\t{}\t{size}\t{}\t{}",
                row.mask,
                u8::from(best == Some(size)),
                w.join(",")
            )?;
        }
    }
    out.flush()
}

fn from_q16(text: &str) -> Result<String> {
    let mut it = text.lines();
    let hdr = it.next().ok_or("MISSING_Q16")?;
    if !hdr.starts_with("mask\tpopcount\tfired_mask\tY\tP_H0_40500\tprevention_proved\t") {
        return Err("Q16_HEADER".into());
    }
    let mut result = format!("{HEADER}\n");
    for row in it {
        let f: Vec<_> = row.split('\t').collect();
        if f.len() != 15 {
            return Err("Q16_COLUMNS".into());
        }
        result.push_str(&format!("{}\t{}\t{}\n", f[0], f[3], f[5]));
    }
    Ok(result)
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("usage: minima N table.tsv | minima --q16 Q16_branches.tsv".into());
    }
    let raw = fs::read_to_string(&args[2]).map_err(|e| e.to_string())?;
    let (bits, raw) = if args[1] == "--q16" {
        (8, from_q16(&raw)?)
    } else {
        (args[1].parse().map_err(|_| "DOMAIN_SIZE")?, raw)
    };
    let ans = solve(bits, &raw)?;
    emit(&mut io::stdout().lock(), &ans).map_err(|e| e.to_string())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("HOLD {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(bits: usize, outcome: impl Fn(usize) -> (bool, bool)) -> String {
        let mut s = format!("{HEADER}\n");
        for d in (0..(1usize << bits)).rev() {
            let (f, e) = outcome(d);
            s += &format!("{d}\t{}\t{}\n", u8::from(!f), u8::from(e));
        }
        s
    }
    fn masks(v: &[Row]) -> Vec<usize> {
        v.iter().map(|r| r.mask).collect()
    }

    #[test]
    fn q16_is_a_fixture_not_a_q17_prediction() {
        let t = table(8, |d| {
            let ok = d & 32 != 0 && d & 130 != 0;
            (ok, ok)
        });
        let a = solve(8, &t).unwrap();
        assert_eq!(masks(&a.breaking), vec![34, 160]);
        assert_eq!(masks(&a.prevention), vec![34, 160]);
        assert_eq!(masks(&a.sufficient), vec![32, 130]);
        assert_eq!(a.sufficient[1].witnesses, vec![(1, 34), (7, 160)]);
        let mut buf = vec![];
        emit(&mut buf, &a).unwrap();
        let s = String::from_utf8(buf).unwrap();
        assert!(s.contains("sufficient\t32\t1\t1\t5=34\n"));
        assert!(s.contains("sufficient\t130\t2\t0\t1=34,7=160\n"));
    }

    #[test]
    fn immediate_deletions_can_miss_a_smaller_success() {
        let t = table(3, |d| (matches!(d, 1 | 6 | 7), d == 7));
        let a = solve(3, &t).unwrap();
        assert_eq!(masks(&a.breaking), vec![1, 6]);
        assert_eq!(masks(&a.prevention), vec![7]);
        assert_eq!(masks(&a.sufficient), vec![3, 5]);
        let t = table(3, |d| (d == 1 || d == 7, d == 7));
        assert_eq!(masks(&solve(3, &t).unwrap().breaking), vec![1]);
    }

    #[test]
    fn rejects_invalid_or_empty_evidence() {
        let t = table(1, |d| (d == 1, d == 1));
        for (row, error) in [
            ("", "MISSING 1"),
            ("1\t?\t0\n", "UNKNOWN 1"),
            ("1\t0\t?\n", "UNKNOWN 1"),
            ("1\t1\t1\n", "CONTRADICTION 1"),
            ("0\t1\t0\n", "DUPLICATE 0"),
            ("1\t1\t0\n", "NO_BREAK"),
            ("1\t0\t0\n", "NO_PREVENTION"),
            ("01\t0\t1\n", "MASK"),
            ("2\t0\t1\n", "MASK"),
            ("1\t0\t1\t\n", "COLUMNS 1"),
        ] {
            assert_eq!(
                solve(1, &format!("{HEADER}\n0\t1\t0\n{row}")).unwrap_err(),
                error
            );
        }
        assert_eq!(
            solve(1, &t.replace("0\t1\t0", "0\t0\t0")).unwrap_err(),
            "FACTUAL_TRAP_ABSENT"
        );
        assert!(solve(0, &t).is_err() && solve(21, &t).is_err());
    }

    #[test]
    fn exhaustive_three_bit_independent_definition() {
        // Each nonempty intervention either maintains P, breaks only, or prevents.
        for code in 0..2187usize {
            let mut label = [0; 8];
            let mut q = code;
            for v in &mut label[1..] {
                *v = q % 3;
                q /= 3;
            }
            let t = table(3, |d| (label[d] > 0, label[d] == 2));
            let got = solve(3, &t);
            if !label.contains(&2) {
                assert!(got.is_err());
                continue;
            }
            let got = got.unwrap();
            let brute = |ok: &dyn Fn(usize) -> bool| -> Vec<usize> {
                (0..8)
                    .filter(|&m| ok(m) && !(0..8).any(|j| j != m && j & m == j && ok(j)))
                    .collect()
            };
            assert_eq!(masks(&got.breaking), brute(&|d| label[d] > 0));
            assert_eq!(masks(&got.prevention), brute(&|d| label[d] == 2));
            assert_eq!(
                masks(&got.sufficient),
                brute(&|k| { (0..8).all(|d| label[d] == 0 || d & k != 0) })
            );
        }
    }
}
