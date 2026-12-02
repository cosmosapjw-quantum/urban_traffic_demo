#!/usr/bin/env python3
"""L6 repair of rule C (first differentiated repair): rule C2 anchors the tie band on the K-th order
statistic of the scores with a common half width z x median standard error (continuous in the
scores, independent of which block is K-th); rule C keeps its recorded pivot-SE band."""
import sys, pathlib
WT = pathlib.Path(sys.argv[1])
S = WT / "crates/metroflow-rust/src"

def sub(path, old, new, count=1):
    p = S / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f"{path}: expected {count} of {old[:70]!r}, found {n}")
    p.write_text(t.replace(old, new))

L = "qim_luti.rs"
sub(L, '''        if !["legacy", "full"].contains(&self.adapter.as_str()) || !["A", "B", "C"].contains(&self.rule.as_str()) {
            return Err(bad("LUTI config: adapter legacy|full, rule A|B|C"));''', '''        if !["legacy", "full"].contains(&self.adapter.as_str()) || !["A", "B", "C", "C2"].contains(&self.rule.as_str()) {
            return Err(bad("LUTI config: adapter legacy|full, rule A|B|C|C2"));''')
sub(L, '''/// Rule C: bounded tie band with continuity, proportional filling of the selected blocks.
fn rule_c(state: &State, judg: &[Judgement], n: u64) -> Plan {''', '''/// Rule C: bounded tie band with continuity, proportional filling of the selected blocks.
fn rule_c(state: &State, judg: &[Judgement], n: u64) -> Plan {
    rule_c_band(state, judg, n, false)
}

/// Rule C2 (repair of C): the band is anchored on the K-th order statistic of the candidate
/// scores (a continuous function of the scores) with the common half width z x median standard
/// error of the candidates, so the band edges do not jump when the K-th block changes identity.
fn rule_c2(state: &State, judg: &[Judgement], n: u64) -> Plan {
    rule_c_band(state, judg, n, true)
}

fn rule_c_band(state: &State, judg: &[Judgement], n: u64, order_statistic: bool) -> Plan {''')
sub(L, '''    if k > 0 {
        let pivot = order[k - 1];
        let (sk, ek) = (judg[pivot].score, judg[pivot].se);
        let z = state.config.tie_z;
        let band = |i: usize| z * (judg[i].se * judg[i].se + ek * ek).sqrt();''', '''    if k > 0 {
        let pivot = order[k - 1];
        let (sk, ek) = (judg[pivot].score, judg[pivot].se);
        let z = state.config.tie_z;
        let common = {
            let mut v: Vec<f64> = c.iter().map(|&i| judg[i].se).collect();
            v.sort_by(f64::total_cmp);
            if v.is_empty() { 0. } else { v[v.len() / 2] }
        };
        let band = |i: usize| if order_statistic { z * common } else { z * (judg[i].se * judg[i].se + ek * ek).sqrt() };''')
sub(L, '''    let p = match rule {
        "A" => rule_a(state, &judg, &acc, n)?,
        "B" => rule_b(state, &judg, n),
        "C" => rule_c(state, &judg, n),
        _ => return Err(bad("rule A|B|C")),
    };''', '''    let p = match rule {
        "A" => rule_a(state, &judg, &acc, n)?,
        "B" => rule_b(state, &judg, n),
        "C" => rule_c(state, &judg, n),
        "C2" => rule_c2(state, &judg, n),
        _ => return Err(bad("rule A|B|C|C2")),
    };''')
sub(L, '''        "B" => rule_b(state, &judg, n_total),
        _ => rule_c(state, &judg, n_total),
    };''', '''        "B" => rule_b(state, &judg, n_total),
        "C2" => rule_c2(state, &judg, n_total),
        _ => rule_c(state, &judg, n_total),
    };''')
sub(L, '''        let (c1, c2) = (rule_c(&st, &j1, 1000), rule_c(&st, &j2, 1000));''', '''        let (c1, c2) = (rule_c(&st, &j1, 1000), rule_c(&st, &j2, 1000));
        let (d1, d2) = (rule_c2(&st, &j1, 1000), rule_c2(&st, &j2, 1000));
        assert_eq!(dist(&d1, &d2), 0, "rule C2: no change inside the band");''')
B = "bin/metroflow-qim-luti.rs"
sub(B, '''            for rule in ["A", "B", "C"] {''', '''            for rule in ["A", "B", "C", "C2"] {''')
print("c2 patched")
