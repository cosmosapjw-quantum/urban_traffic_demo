#!/usr/bin/env python3
"""L2 patch: rules with an explicit bus-km budget (`<rule>@<bus_km>`: greedy by the rule's criterion)."""
import sys, pathlib
p = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/transit_plan.rs"
t = p.read_text()
old = '''    let lead = argmax(&lf);
    let budget = lead.planned_bus_km;
    let chosen: Vec<u32> = match rule {
        "load" => vec![lead.chain],
        "denied" => vec![argmax(&|s: &ChainStat| s.denied).chain],
        "delay" => vec![argmax(&|s: &ChainStat| s.wait_sum_s).chain],
        "marginal" => {'''
new = '''    let lead = argmax(&lf);
    // `<rule>@<bus_km>`: every rule fills an explicit budget greedily by its own criterion.
    let (rule, explicit) = match rule.split_once('@') {
        Some((r, b)) => (r, Some(b.parse::<f64>().map_err(|_| bad("transit plan budget: <rule>@<bus_km>"))?)),
        None => (rule, None),
    };
    let budget = explicit.unwrap_or(lead.planned_bus_km);
    let greedy = |key: &dyn Fn(&ChainStat) -> f64| -> Vec<u32> {
        let mut v: Vec<&ChainStat> = stats.iter().filter(|s| s.planned_bus_km > 0.).collect();
        v.sort_by(|a, b| key(b).total_cmp(&key(a)).then(a.chain.cmp(&b.chain)));
        let (mut used, mut out) = (0., Vec::new());
        for s in v {
            if used + s.planned_bus_km <= budget + 1e-9 {
                used += s.planned_bus_km;
                out.push(s.chain);
            }
        }
        out
    };
    let chosen: Vec<u32> = match (rule, explicit) {
        ("load", Some(_)) => greedy(&lf),
        ("denied", Some(_)) => greedy(&|s: &ChainStat| s.denied),
        ("delay", Some(_)) => greedy(&|s: &ChainStat| s.wait_sum_s),
        ("load", None) => vec![lead.chain],
        ("denied", None) => vec![argmax(&|s: &ChainStat| s.denied).chain],
        ("delay", None) => vec![argmax(&|s: &ChainStat| s.wait_sum_s).chain],
        ("marginal", _) => {'''
assert t.count(old) == 1
t = t.replace(old, new)
t = t.replace('''        _ => return Err(bad("transit plan rule: load | denied | delay | marginal")),''',
              '''        _ => return Err(bad("transit plan rule: load | denied | delay | marginal, optionally @<bus_km>")),''')
old2 = '''        let (m, r) = select("marginal", &stats, 900.).unwrap();'''
new2 = '''        assert_eq!(select("denied@300", &stats, 900.).unwrap().0, vec![2, 3], "greedy by denied within 300 bus-km");
        assert_eq!(select("load@300", &stats, 900.).unwrap().0, vec![1], "greedy by load factor within 300 bus-km");
        let (m, r) = select("marginal", &stats, 900.).unwrap();'''
assert t.count(old2) == 1
t = t.replace(old2, new2)
p.write_text(t)
# LUTI config accepts prior:<rule>@<budget>
q = pathlib.Path(sys.argv[1]) / "crates/metroflow-rust/src/qim_luti.rs"
u = q.read_text()
old3 = '''            Some(r) if ["load", "denied", "delay", "marginal"].contains(&r) => {}'''
new3 = '''            Some(r) if ["load", "denied", "delay", "marginal"].contains(&r.split('@').next().unwrap_or("")) => {}'''
assert u.count(old3) == 1
q.write_text(u.replace(old3, new3))
print("budget patched")
