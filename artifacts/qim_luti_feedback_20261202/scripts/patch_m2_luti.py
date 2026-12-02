#!/usr/bin/env python3
"""Review repairs of the LUTI operator: rule C3 (label-invariant tie band), legacy adapter refused
for tie-band rules, provenance binding of the day (multimodal input, engine spec, prior-day report),
stricter adapters, band records, perturbation metrics. usage: patch_m2_luti.py WORKTREE"""
import pathlib, sys

W = pathlib.Path(sys.argv[1]) / 'crates/metroflow-rust/src'


def sub(path, old, new, count=1):
    p = W / path
    t = p.read_text()
    n = t.count(old)
    if n != count:
        raise SystemExit(f'{path}: expected {count} of {old[:80]!r}, found {n}')
    p.write_text(t.replace(old, new))


L = 'qim_luti.rs'
sub(L, '''//!      residents fill the selected blocks in proportion to their capacity.''', '''//!      residents fill the selected blocks in proportion to their capacity. Kept for comparison:
//!      with the within-day standard errors the band holds tens of blocks, so the label order
//!      decides (review finding, Section L of the report);
//!   C2 C with the band centred on the 10th order statistic and the common half width z x median
//!      SE; the same label-ordered tie-break (kept for comparison);
//!   C3 label-invariant tie band: every candidate not distinguishable from or better than the
//!      10th score (score >= s_10 - z x median SE) shares the in-migrants in proportion to its
//!      developable capacity (vacancy + one site), with no ordering inside the band; projects
//!      where the share exceeds the vacancy (at most 10, largest shortfall); in-migrants the band
//!      cannot house go to the other candidates' vacancies in proportion to vacancy.
//! The calendar caps work legs at the city's jobs (fixed work target): in-migrants add service
//! legs and spread the fixed work legs over more homes; this is not induced demand.''')
sub(L, '''    /// "A" | "B" | "C"
    pub rule: String,''', '''    /// "A" | "B" | "C" | "C2" | "C3"
    pub rule: String,''')
sub(L, '''        if !["legacy", "full"].contains(&self.adapter.as_str()) || !["A", "B", "C", "C2"].contains(&self.rule.as_str()) {
            return Err(bad("LUTI config: adapter legacy|full, rule A|B|C|C2"));
        }''', '''        if !["legacy", "full"].contains(&self.adapter.as_str()) || !["A", "B", "C", "C2", "C3"].contains(&self.rule.as_str()) {
            return Err(bad("LUTI config: adapter legacy|full, rule A|B|C|C2|C3"));
        }
        if self.adapter == "legacy" && ["C", "C2", "C3"].contains(&self.rule.as_str()) {
            return Err(bad("LUTI config: tie-band rules need score standard errors (adapter full)"));
        }''')
sub(L, '''            Some(r) if ["load", "denied", "delay", "marginal"].contains(&r.split('@').next().unwrap_or("")) => {}
            Some(_) => return Err(bad("LUTI config: prior:load|denied|delay|marginal")),''', '''            Some(r) => {
                let (rule, budget) = match r.split_once('@') {
                    Some((x, b)) => (x, Some(b)),
                    None => (r, None),
                };
                if !["load", "denied", "delay", "marginal"].contains(&rule)
                    || budget.is_some_and(|b| b.parse::<f64>().map_or(true, |x| !(x.is_finite() && x >= 0.)))
                {
                    return Err(bad("LUTI config: prior:load|denied|delay|marginal[@bus_km]"));
                }
            }''')
sub(L, '''    #[serde(default)]
    pub services: Vec<String>,
}''', '''    #[serde(default)]
    pub services: Vec<String>,
    /// Identity of the multimodal input of this epoch's day; the day's records must carry it.
    #[serde(default)]
    pub mm_identity: String,
    /// Engine run spec of the campaign's days without its `mm=` part (fixed at the first step).
    #[serde(default)]
    pub run_spec: String,
}''')
sub(L, '''fn digest<T: Serialize>(x: &T) -> CoreResult<String> {''', '''/// Engine run spec without its multimodal input part.
pub fn spec_without_mm(s: &str) -> String {
    s.split(';').filter(|p| !p.starts_with("mm=")).collect::<Vec<_>>().join(";")
}
fn digest<T: Serialize>(x: &T) -> CoreResult<String> {''')
sub(L, '''        return Err(bad("LUTI: the day is not complete (end 86,400 s required)"));
    }''', '''        return Err(bad("LUTI: the day is not complete (end 86,400 s required)"));
    }
    let spec = b["run_spec"].as_str().unwrap_or("");
    if !state.mm_identity.is_empty() && !spec.split(';').any(|p| p == format!("mm={}", state.mm_identity)) {
        return Err(bad("LUTI: the access record is not of this epoch's multimodal input"));
    }
    if !state.run_spec.is_empty() && spec_without_mm(spec) != state.run_spec {
        return Err(bad("LUTI: the day ran another engine spec than the campaign's days"));
    }
    if access["full"]["schema"].as_str() != Some("qim_access_full_v1") {
        return Err(bad("access: full record schema"));
    }''')
sub(L, '''                if e > stamp {
                    continue;
                }''', '''                if e > stamp + 1e-6 {
                    return Err(bad("access: a legacy D08 row ends after the day"));
                }''')
sub(L, '''                score.insert(r["block"].as_str().unwrap_or("").to_string(), (num(&r["composite"][2]).unwrap_or(0.), 0.));''',
    '''                score.insert(r["block"].as_str().ok_or_else(|| bad("snapshot block"))?.to_string(), (num(&r["composite"][2]).ok_or_else(|| bad("legacy composite"))?, 0.));''')
sub(L, '''    pub pending: u64,
}''', '''    pub pending: u64,
    /// Tie-band rules: (half width, blocks above the band, blocks in the band or S of C3).
    pub band: Option<[f64; 3]>,
}''')
sub(L, '''    Ok(Plan { placed, projects, pending: s1.pending_increment })''', '''    Ok(Plan { placed, projects, pending: s1.pending_increment, band: None })''')
sub(L, '''    Plan { placed, projects, pending: n - total }''', '''    Plan { placed, projects, pending: n - total, band: None }''')
sub(L, '''    let mut chosen: Vec<usize> = Vec::new();
    if k > 0 {''', '''    let mut chosen: Vec<usize> = Vec::new();
    let mut band_rec = [0f64; 3];
    if k > 0 {''')
sub(L, '''        let mut tied: Vec<usize> = order.iter().copied().filter(|&i| (judg[i].score - sk).abs() <= band(i)).collect();''',
    '''        let mut tied: Vec<usize> = order.iter().copied().filter(|&i| (judg[i].score - sk).abs() <= band(i)).collect();
        band_rec = [if order_statistic { z * common } else { z * ek * std::f64::consts::SQRT_2 }, above.len() as f64, tied.len() as f64];''')
sub(L, '''    Plan { placed, projects, pending: left }
}

/// Growth decision''', '''    Plan { placed, projects, pending: left, band: Some(band_rec) }
}

/// Rule C3 (second repair of the tie band, label invariant): S = the candidates whose score is not
/// distinguishable from or better than the K-th order statistic (score >= s_K - z x median SE).
/// The in-migrants are water-filled over S in proportion to developable capacity (vacancy + one
/// site): ties are shared, never broken by label or continuity. Projects where the share exceeds
/// the vacancy, at most 10 by largest shortfall (others capped at their vacancy, recomputed); what
/// S cannot house goes to the other candidates' vacancies in proportion to vacancy. Only exact
/// equalities of real shares are resolved by stock order (largest-remainder rounding, one unit).
fn rule_c3(state: &State, judg: &[Judgement], n: u64) -> Plan {
    let c = candidates(state, judg);
    let mut sc: Vec<f64> = c.iter().map(|&i| judg[i].score).collect();
    sc.sort_by(|a, b| b.total_cmp(a));
    let k = SITES_PER_EPOCH.min(sc.len());
    if k == 0 {
        return Plan { placed: vec![0; state.stocks.len()], projects: Vec::new(), pending: n, band: Some([0., 0., 0.]) };
    }
    let sk = sc[k - 1];
    let mut ses: Vec<f64> = c.iter().map(|&i| judg[i].se).collect();
    ses.sort_by(f64::total_cmp);
    let h = state.config.tie_z * ses[ses.len() / 2];
    let s: Vec<usize> = c.iter().copied().filter(|&i| judg[i].score >= sk - h).collect();
    let above = s.iter().filter(|&&i| judg[i].score > sk + h).count();
    let vac: Vec<u64> = s.iter().map(|&i| state.stocks[i].capacity() - state.stocks[i].residents()).collect();
    let site: Vec<u64> = s.iter().map(|&i| site_units(state.stocks[i].capacity())).collect();
    let w: Vec<f64> = (0..s.len()).map(|q| (vac[q] + site[q]) as f64).collect();
    let mut allowed = vec![true; s.len()];
    let mut x;
    loop {
        let cap: Vec<u64> = (0..s.len()).map(|q| vac[q] + if allowed[q] { site[q] } else { 0 }).collect();
        x = water_fill(n, &w, &cap);
        let mut need: Vec<(u64, usize)> = (0..s.len()).filter(|&q| allowed[q] && x[q] > vac[q]).map(|q| (x[q] - vac[q], q)).collect();
        if need.len() <= SITES_PER_EPOCH {
            break;
        }
        need.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for &(_, q) in &need[SITES_PER_EPOCH..] {
            allowed[q] = false;
        }
    }
    let mut placed = vec![0u64; state.stocks.len()];
    let mut projects = Vec::new();
    let mut left = n;
    for (q, &i) in s.iter().enumerate() {
        placed[i] = x[q];
        left -= x[q];
        if x[q] > vac[q] {
            projects.push((i, site[q]));
        }
    }
    if left > 0 {
        let rest: Vec<usize> = c.iter().copied().filter(|i| !s.contains(i)).collect();
        let cap: Vec<u64> = rest.iter().map(|&i| state.stocks[i].capacity() - state.stocks[i].residents()).collect();
        let w: Vec<f64> = cap.iter().map(|&v| v as f64).collect();
        let y = water_fill(left, &w, &cap);
        for (q, &i) in rest.iter().enumerate() {
            placed[i] += y[q];
            left -= y[q];
        }
    }
    Plan { placed, projects, pending: left, band: Some([h, above as f64, s.len() as f64]) }
}

/// Growth decision''')
sub(L, '''        "C2" => rule_c2(state, &judg, n),
        _ => return Err(bad("rule A|B|C|C2")),''', '''        "C2" => rule_c2(state, &judg, n),
        "C3" => rule_c3(state, &judg, n),
        _ => return Err(bad("rule A|B|C|C2|C3")),''')
sub(L, '''        "C2" => rule_c2(state, &judg, n_total),
        _ => rule_c(state, &judg, n_total),''', '''        "C2" => rule_c2(state, &judg, n_total),
        "C3" => rule_c3(state, &judg, n_total),
        _ => rule_c(state, &judg, n_total),''')
sub(L, '''    let mut next = state.clone();
    let mut added = vec![0u64; state.stocks.len()];''', '''    let mut next = state.clone();
    if next.run_spec.is_empty() {
        next.run_spec = spec_without_mm(access["binding"]["run_spec"].as_str().unwrap_or(""));
    }
    let mut added = vec![0u64; state.stocks.len()];''')
sub(L, '''"pending": plan.pending, "projects": plan.projects.len(),''', '''"pending": plan.pending, "projects": plan.projects.len(), "band": plan.band, "run_spec": next.run_spec,''')
# tests
sub(L, '''            services: vec![],
        }
    }''', '''            services: vec![],
            mm_identity: String::new(),
            run_spec: String::new(),
        }
    }''')
sub(L, '''"full": {"end_s": DAY, "total_opportunities": 1000., "rows": rows}''', '''"full": {"schema": "qim_access_full_v1", "end_s": DAY, "total_opportunities": 1000., "rows": rows}''')
sub(L, '''        assert!(dist(&b1, &b2) <= 4, "rule B: continuous up to rounding, got {}", dist(&b1, &b2));
    }
}''', '''        assert!(dist(&b1, &b2) <= 4, "rule B: continuous up to rounding, got {}", dist(&b1, &b2));
        let (e1, e2) = (rule_c3(&st, &j1, 1000), rule_c3(&st, &j2, 1000));
        assert_eq!(dist(&e1, &e2), 0, "rule C3: no change inside the band");
    }

    /// The same 14 blocks under two labellings whose sort orders are reversed; all are tied with
    /// the 10th score. C3 gives every block the same placement under both labellings (up to one
    /// resident of rounding); C2 picks the 10 lowest labels, so the labelling decides.
    #[test]
    fn c3_is_label_invariant_c2_is_not() {
        let run = |label: &dyn Fn(usize) -> String, rule: &str| -> Vec<(usize, u64)> {
            let mut blocks: Vec<(String, usize)> = (0..14).map(|q| (label(q), q)).collect();
            blocks.sort();
            let names: Vec<String> = blocks.iter().map(|b| b.0.clone()).collect();
            let stocks: Vec<(&str, u64, u64)> = blocks.iter().zip(&names).map(|(b, nm)| (nm.as_str(), 100, 150 + 13 * b.1 as u64)).collect();
            let mut st = state(stocks, rule);
            st.config.increment = 600;
            let judg: Vec<Judgement> = blocks.iter().map(|b| Judgement { block: b.0.clone(), eligible: true, no_observation: false, cost_s: Some(900.),
                score: 10. + 0.01 * b.1 as f64, se: 1. }).collect();
            let p = if rule == "C3" { rule_c3(&st, &judg, 600) } else { rule_c2(&st, &judg, 600) };
            assert_eq!(p.placed.iter().sum::<u64>() + p.pending, 600);
            let mut out: Vec<(usize, u64)> = blocks.iter().enumerate().map(|(i, b)| (b.1, p.placed[i])).collect();
            out.sort();
            out
        };
        let la = |q: usize| format!("b{q:02}");
        let lb = |q: usize| format!("z{:02}", 13 - q);
        let (a, b) = (run(&la, "C3"), run(&lb, "C3"));
        assert!(a.iter().zip(&b).all(|(x, y)| x.1.abs_diff(y.1) <= 1), "C3 label invariant: {a:?} vs {b:?}");
        assert!(a.iter().all(|x| x.1 > 0), "C3 shares the band: {a:?}");
        let (c, d) = (run(&la, "C2"), run(&lb, "C2"));
        assert!(c.iter().zip(&d).map(|(x, y)| x.1.abs_diff(y.1)).sum::<u64>() > 100, "C2 decided by labels: {c:?} vs {d:?}");
        let mut cfg = state(vec![("x", 1, 2)], "C3").config;
        cfg.adapter = "legacy".into();
        assert!(cfg.check().is_err(), "tie-band rules refused with the legacy adapter");
        cfg.adapter = "full".into();
        cfg.service = "prior:load@x".into();
        assert!(cfg.check().is_err());
        cfg.service = "prior:load@1600".into();
        assert!(cfg.check().is_ok());
    }
}''')
print('luti patched')

B = 'bin/metroflow-qim-luti.rs'
sub(B, '''            write(&dir.join("snapshot_0.json"), &snapshot)?;''', '''            let mut state = state;
            state.mm_identity = mm["identity"].as_str().unwrap_or("").into();
            write(&dir.join("snapshot_0.json"), &snapshot)?;''')
sub(B, '''                    let report = read(Path::new(a.get(7).ok_or("prior:<rule> needs the day report of epoch N")?))?;''',
    '''                    let report = read(Path::new(a.get(7).ok_or("prior:<rule> needs the day report of epoch N")?))?;
                    // The report must be the completed day of epoch N: its run spec (with the
                    // multimodal input) is the access record's, and it ended at 86,400 s.
                    if report["run_spec"] != access["binding"]["run_spec"] || report["time_s"].as_f64() != Some(86400.)
                        || (!state.mm_identity.is_empty() && report["multimodal"]["input_identity"].as_str() != Some(state.mm_identity.as_str()))
                    {
                        return Err("prior plan: the day report is not the completed day of epoch N".into());
                    }''')
sub(B, '''            let m = n + 1;
            write(&dir.join(format!("snapshot_{m}.json")), &snap)?;''', '''            let m = n + 1;
            next.mm_identity = mm["identity"].as_str().unwrap_or("").into();
            write(&dir.join(format!("snapshot_{m}.json")), &snap)?;''')
sub(B, '''            for rule in ["A", "B", "C", "C2"] {
                let (base, _) = plan_for(&state, &access, rule).map_err(|e| e.to_string())?;''', '''            for rule in ["A", "B", "C", "C2", "C3"] {
                if state.config.adapter == "legacy" && rule.starts_with('C') {
                    continue;
                }
                let (base, _) = plan_for(&state, &access, rule).map_err(|e| e.to_string())?;''')
sub(B, '''                let (mut moved, mut proj, mut changed) = (Vec::new(), Vec::new(), 0u64);''', '''                // residents moved = half the L1 distance of the placements (exact, may be x.5);
                // projects moved = half the symmetric difference of the project blocks.
                let (mut moved, mut proj, mut changed) = (Vec::<f64>::new(), Vec::<f64>::new(), 0u64);''')
sub(B, '''                    let d: u64 = p.placed.iter().zip(&base.placed).map(|(x, y)| x.abs_diff(*y)).sum::<u64>() / 2;
                    moved.push(d);
                    proj.push(projects(&p).symmetric_difference(&projects(&base)).count() as u64 / 2);
                    if d > 0 {
                        changed += 1;
                    }''', '''                    let l1: u64 = p.placed.iter().zip(&base.placed).map(|(x, y)| x.abs_diff(*y)).sum::<u64>() + p.pending.abs_diff(base.pending);
                    moved.push(l1 as f64 / 2.);
                    proj.push(projects(&p).symmetric_difference(&projects(&base)).count() as f64 / 2.);
                    if l1 > 0 {
                        changed += 1;
                    }''')
sub(B, '''                out.insert(rule.into(), json!({"samples": samples, "changed_samples": changed, "residents_moved_mean": moved.iter().sum::<u64>() as f64 / samples.max(1) as f64,
                    "residents_moved_max": moved.iter().max(), "projects_moved_mean": proj.iter().sum::<u64>() as f64 / samples.max(1) as f64, "projects_moved_max": proj.iter().max()}));''',
    '''                let mx = |v: &Vec<f64>| v.iter().copied().fold(0., f64::max);
                out.insert(rule.into(), json!({"samples": samples, "changed_samples": changed, "residents_moved_mean": moved.iter().sum::<f64>() / samples.max(1) as f64,
                    "residents_moved_max": mx(&moved), "projects_moved_mean": proj.iter().sum::<f64>() / samples.max(1) as f64, "projects_moved_max": mx(&proj), "band": base.band}));''')
print('bin patched')
