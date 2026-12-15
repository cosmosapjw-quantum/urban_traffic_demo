#!/usr/bin/env python3
"""L2 patch: per-line service metrics, multi-chain upgrade service, prior-day line selection rules."""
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

M = "v1_qim_mm.rs"
# p95 in the quantile summaries (report only)
sub(M, '''    serde_json::json!({"n": x.len(), "mean": x.iter().sum::<f64>() / x.len() as f64, "p50": q(0.5), "p90": q(0.9), "p99": q(0.99), "max": x[x.len() - 1]})''',
    '''    serde_json::json!({"n": x.len(), "mean": x.iter().sum::<f64>() / x.len() as f64, "p50": q(0.5), "p90": q(0.9), "p95": q(0.95), "p99": q(0.99), "max": x[x.len() - 1]})''')
# per-line metrics from the person trips (first-ride attribution) and the runs
sub(M, '''        // Transit service by line.
        let mut lines = Vec::new();
        for (li, l) in mm.net.lines.iter().enumerate() {''', '''        // Per line, attributed to the first ride of each transit person (exact for one-ride trips):
        // [boarders completed, their summed wait, denied boardings, stranded after the last run with
        // this line next, still waiting for it at the report time, waits of completed first riders].
        let mut per_line: Vec<[f64; 5]> = vec![[0.; 5]; mm.net.lines.len()];
        let mut line_waits: Vec<Vec<f64>> = vec![Vec::new(); mm.net.lines.len()];
        let mut multi_ride_denied = 0u64;
        for x in mm.trips.iter().filter(|x| x.mode == MODE_TRANSIT && !x.plan.is_empty()) {
            let first = x.plan[0].0 as usize;
            let cur = x.plan[(x.k as usize).min(x.plan.len() - 1)].0 as usize;
            if x.status == ST_DONE {
                per_line[first][0] += 1.;
                per_line[first][1] += x.wait;
                line_waits[first].push(x.wait);
            }
            per_line[first][2] += x.denied as f64;
            if x.denied > 0 && x.plan.len() > 1 {
                multi_ride_denied += 1;
            }
            if x.status == ST_STRANDED && x.reason == R_NO_ITINERARY_LEFT {
                per_line[cur][3] += 1.;
            }
            if x.status == ST_WAITING {
                per_line[cur][4] += 1.;
            }
        }
        // Transit service by line.
        let mut lines = Vec::new();
        for (li, l) in mm.net.lines.iter().enumerate() {''')
sub(M, '''                "late_at_last_stop_s": quantiles(done.iter().map(|r| r.late).collect()), "line_index": li}));''',
    '''                "late_at_last_stop_s": quantiles(done.iter().map(|r| r.late).collect()), "line_index": li,
                "planned_bus_km": l.runs.len() as f64 * len_m / 1000.,
                "actual_bus_km": rs.iter().map(|r| if r.done { len_m } else { l.leg_m.iter().take((r.next as usize).saturating_sub(1)).sum::<f64>() }).sum::<f64>() / 1000.,
                "first_ride_completed": per_line[li][0], "first_ride_wait_sum_s": per_line[li][1], "first_ride_wait_s": quantiles(line_waits[li].clone()),
                "denied_first_ride_attribution": per_line[li][2], "stranded_after_last_run": per_line[li][3], "waiting_at_report": per_line[li][4]}));''')
sub(M, '''            "by_mode": modes, "lines": lines, "peak_active_runs": peak, "counters": counters,''',
    '''            "by_mode": modes, "lines": lines, "peak_active_runs": peak, "counters": counters,
            "line_attribution": {"rule": "first ride of each transit person (exact for one-ride trips)", "multi_ride_persons_denied": multi_ride_denied},''')

P = "qim_mm_prepare.rs"
sub(P, '''    /// chain N of the arterial design); the planner picks N from an earlier day's observed loads.
    ArterialTargeted(u8),
}''', '''    /// chain N of the arterial design); the planner picks N from an earlier day's observed loads.
    ArterialTargeted(u8),
    /// Arterial-base lines with the high periods on a set of chains (`arterial-upgrade:1,3`; bit
    /// c-1 of the mask = chain c), chosen by a prior-day rule (`transit_plan`).
    ArterialUpgrade(u64),
}''')
sub(P, '''            _ => return Err(bad("service must be none, original24, k12paired48, arterial-base, arterial-high or arterial-targeted:N")),''',
    '''            t if t.starts_with("arterial-upgrade:") => {
                let mut mask = 0u64;
                for x in t["arterial-upgrade:".len()..].split(',') {
                    let c: u32 = x.trim().parse().map_err(|_| bad("arterial-upgrade:C1,C2,... with chain numbers 1..64"))?;
                    if !(1..=64).contains(&c) {
                        return Err(bad("arterial-upgrade:C1,C2,... with chain numbers 1..64"));
                    }
                    mask |= 1u64 << (c - 1);
                }
                Service::ArterialUpgrade(mask)
            }
            _ => return Err(bad("service must be none, original24, k12paired48, arterial-base, arterial-high, arterial-targeted:N or arterial-upgrade:C1,C2")),''')
sub(P, '''        if let Service::ArterialTargeted(c) = self {
            return format!("arterial-targeted:{c}");
        }''', '''        if let Service::ArterialTargeted(c) = self {
            return format!("arterial-targeted:{c}");
        }
        if let Service::ArterialUpgrade(m) = self {
            let cs: Vec<String> = (0..64).filter(|b| m >> b & 1 == 1).map(|b| (b + 1).to_string()).collect();
            return format!("arterial-upgrade:{}", cs.join(","));
        }''')
sub(P, '''            Service::ArterialTargeted(_) => unreachable!(),
        }''', '''            Service::ArterialTargeted(_) | Service::ArterialUpgrade(_) => unreachable!(),
        }''')
sub(P, '''    upgrade: Option<(usize, &[(f64, f64, f64)])>,
) -> CoreResult<(Vec<Line>, Value)> {''', '''    upgrade: Option<(u64, &[(f64, f64, f64)], bool)>,
) -> CoreResult<(Vec<Line>, Value)> {''')
sub(P, '''            let dep = match upgrade {
                Some((u, hp)) if u == c + 1 => departures(hp),
                _ => deps.clone(),
            };''', '''            let dep = match upgrade {
                Some((m, hp, _)) if c < 64 && m >> c & 1 == 1 => departures(hp),
                _ => deps.clone(),
            };''')
sub(P, '''    if let Some((u, hp)) = upgrade {
        design["upgraded_chain"] = json!({"chain": u, "periods": hp});
    }''', '''    if let Some((m, hp, single)) = upgrade {
        if single {
            design["upgraded_chain"] = json!({"chain": m.trailing_zeros() as usize + 1, "periods": hp});
        } else {
            let cs: Vec<usize> = (0..64).filter(|b| m >> b & 1 == 1).map(|b| b + 1).collect();
            design["upgraded_chains"] = json!({"chains": cs, "periods": hp});
        }
    }''')
sub(P, '''            let (l, d) = arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., Some((c as usize, &high_periods[..])))?;
            if !l.iter().any(|x| x.id.starts_with(&format!("art-{:02}-", c))) {
                return Err(bad("arterial-targeted: no such chain"));
            }
            (l, d)
        }''', '''            let (l, d) = arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., Some((1u64 << (c - 1), &high_periods[..], true)))?;
            if !l.iter().any(|x| x.id.starts_with(&format!("art-{:02}-", c))) {
                return Err(bad("arterial-targeted: no such chain"));
            }
            (l, d)
        }
        Service::ArterialUpgrade(m) => {
            let (l, d) = arterial_lines(&sections, &node_ix, &xy, &net, &ids, &base_periods, 60., Some((m, &high_periods[..], false)))?;
            for b in (0..64).filter(|b| m >> b & 1 == 1) {
                if !l.iter().any(|x| x.id.starts_with(&format!("art-{:02}-", b + 1))) {
                    return Err(bad("arterial-upgrade: no such chain"));
                }
            }
            (l, d)
        }''')

(S / "transit_plan.rs").write_text(r'''//! Prior-day transit planning (`qim-transit-plan-v1`): which arterial chains get the high
//! frequency on the next day, chosen only from an earlier day's observed service (the run report
//! of that completed day). Rules, each under the bus-km budget of the load-factor choice:
//!   load      the chain with the highest load factor (passenger-km over place-km of completed runs);
//!   denied    the chain with the most denied boardings (first-ride attribution);
//!   delay     the chain with the largest summed waiting time of its completed first riders;
//!   marginal  chains by estimated saved person-seconds per added bus-km, greedily within the
//!             budget: boardings x h/4 (random arrivals wait h/2; doubling the frequency halves it)
//!             plus denied boardings x h/2, with h the time-weighted base headway of the input.
//! The upgrade doubles every departure of the chain, so it adds the chain's base bus-km. The
//! saving model of `marginal` is an uncalibrated planning heuristic, not an observed quantity.
use crate::core_error::{CoreError, CoreResult};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const PLAN_ID: &str = "qim-transit-plan-v1";

fn bad(s: impl Into<String>) -> CoreError {
    CoreError::value(s.into())
}

#[derive(Clone, Debug, Default)]
pub struct ChainStat {
    pub chain: u32,
    pub pass_km: f64,
    pub place_km: f64,
    pub boardings: f64,
    pub denied: f64,
    pub wait_sum_s: f64,
    pub planned_bus_km: f64,
}

/// Chain statistics from a day report (`report.multimodal.lines`, arterial lines `art-CC-f|b`).
pub fn chain_stats(report: &Value) -> CoreResult<Vec<ChainStat>> {
    let lines = report["multimodal"]["lines"].as_array().ok_or_else(|| bad("transit plan: report has no multimodal lines"))?;
    let mut by: BTreeMap<u32, ChainStat> = BTreeMap::new();
    for l in lines {
        let id = l["line"].as_str().unwrap_or("");
        let Some(c) = id.strip_prefix("art-").and_then(|x| x.get(..2)).and_then(|x| x.parse::<u32>().ok()) else { continue };
        let f = |k: &str| l[k].as_f64().unwrap_or(0.);
        let e = by.entry(c).or_insert(ChainStat { chain: c, ..Default::default() });
        let len_km = f("length_m") / 1000.;
        e.pass_km += f("passenger_km");
        e.place_km += f("runs_completed") * f("capacity") * len_km;
        e.boardings += f("boardings");
        e.denied += f("denied_first_ride_attribution");
        e.wait_sum_s += f("first_ride_wait_sum_s");
        e.planned_bus_km += f("planned_bus_km");
    }
    if by.is_empty() {
        return Err(bad("transit plan: no arterial chain in the report"));
    }
    Ok(by.into_values().collect())
}

/// Time-weighted mean headway (s) of service periods (start, end, headway).
pub fn mean_headway(periods: &[(f64, f64, f64)]) -> f64 {
    let d: f64 = periods.iter().map(|p| p.1 - p.0).sum();
    periods.iter().map(|p| (p.1 - p.0) * p.2).sum::<f64>() / d.max(1e-9)
}

/// Apply a rule; returns the upgraded chains (ascending) and the decision record.
pub fn select(rule: &str, stats: &[ChainStat], base_headway_s: f64) -> CoreResult<(Vec<u32>, Value)> {
    let lf = |s: &ChainStat| if s.place_km > 0. { s.pass_km / s.place_km } else { 0. };
    let argmax = |key: &dyn Fn(&ChainStat) -> f64| -> &ChainStat {
        let mut best = &stats[0];
        for s in stats {
            if key(s) > key(best) + 1e-12 {
                best = s;
            }
        }
        best
    };
    let lead = argmax(&lf);
    let budget = lead.planned_bus_km;
    let chosen: Vec<u32> = match rule {
        "load" => vec![lead.chain],
        "denied" => vec![argmax(&|s: &ChainStat| s.denied).chain],
        "delay" => vec![argmax(&|s: &ChainStat| s.wait_sum_s).chain],
        "marginal" => {
            let h = base_headway_s;
            let mut v: Vec<(f64, &ChainStat)> = stats.iter().filter(|s| s.planned_bus_km > 0.)
                .map(|s| ((s.boardings * h / 4. + s.denied * h / 2.) / s.planned_bus_km, s)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.chain.cmp(&b.1.chain)));
            let (mut used, mut out) = (0., Vec::new());
            for (_, s) in v {
                if used + s.planned_bus_km <= budget + 1e-9 {
                    used += s.planned_bus_km;
                    out.push(s.chain);
                }
            }
            if out.is_empty() {
                out.push(lead.chain);
            }
            out
        }
        _ => return Err(bad("transit plan rule: load | denied | delay | marginal")),
    };
    let mut chosen = chosen;
    chosen.sort_unstable();
    let added: f64 = stats.iter().filter(|s| chosen.contains(&s.chain)).map(|s| s.planned_bus_km).sum();
    let rec = json!({"plan": PLAN_ID, "rule": rule, "chains": chosen, "added_bus_km": added, "budget_bus_km_of_load_rule": budget,
        "base_headway_s": base_headway_s,
        "stats": stats.iter().map(|s| json!({"chain": s.chain, "load_factor": lf(s), "passenger_km": s.pass_km, "boardings": s.boardings,
            "denied": s.denied, "first_ride_wait_sum_s": s.wait_sum_s, "planned_bus_km": s.planned_bus_km})).collect::<Vec<_>>()});
    Ok((chosen, rec))
}

/// Service id of an upgrade set.
pub fn service_id(chains: &[u32]) -> String {
    format!("arterial-upgrade:{}", chains.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_pick_by_their_own_criterion_within_the_budget() {
        let s = |c, pass, place, b, d, w, k| ChainStat { chain: c, pass_km: pass, place_km: place, boardings: b, denied: d, wait_sum_s: w, planned_bus_km: k };
        let stats = vec![s(1, 50., 100., 100., 0., 1e4, 300.), s(2, 30., 100., 400., 50., 9e4, 100.), s(3, 20., 100., 300., 10., 2e4, 150.)];
        assert_eq!(select("load", &stats, 900.).unwrap().0, vec![1]);
        assert_eq!(select("denied", &stats, 900.).unwrap().0, vec![2]);
        assert_eq!(select("delay", &stats, 900.).unwrap().0, vec![2]);
        let (m, r) = select("marginal", &stats, 900.).unwrap();
        assert_eq!(m, vec![2, 3], "best benefit per bus-km first, within 300 bus-km");
        assert!(r["added_bus_km"].as_f64().unwrap() <= 300.);
        assert_eq!(service_id(&m), "arterial-upgrade:2,3");
        assert!((mean_headway(&[(0., 100., 600.), (100., 300., 1200.)]) - 1000.).abs() < 1e-9);
    }
}
''')
sub("lib.rs", """#[cfg(feature="native-cli")]
pub mod qim_luti;""", """#[cfg(feature="native-cli")]
pub mod qim_luti;
#[cfg(feature="native-cli")]
pub mod transit_plan;""")
print("patched l2")
