//! Prior-day transit planning (`qim-transit-plan-v1`): which arterial chains get the high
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
        ("marginal", _) => {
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
        _ => return Err(bad("transit plan rule: load | denied | delay | marginal, optionally @<bus_km>")),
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
        assert_eq!(select("denied@300", &stats, 900.).unwrap().0, vec![2, 3], "greedy by denied within 300 bus-km");
        assert_eq!(select("load@300", &stats, 900.).unwrap().0, vec![1], "greedy by load factor within 300 bus-km");
        let (m, r) = select("marginal", &stats, 900.).unwrap();
        assert_eq!(m, vec![2, 3], "best benefit per bus-km first, within 300 bus-km");
        assert!(r["added_bus_km"].as_f64().unwrap() <= 300.);
        assert_eq!(service_id(&m), "arterial-upgrade:2,3");
        assert!((mean_headway(&[(0., 100., 600.), (100., 300., 1200.)]) - 1000.).abs() < 1e-9);
    }
}
