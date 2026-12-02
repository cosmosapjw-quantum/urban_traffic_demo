//! Prior-day transit planning (`qim-transit-plan-v1`): which arterial chains get the high
//! frequency on the next day, chosen only from an earlier day's observed service (the run report
//! of that completed day). Rules, each under a bus-km budget:
//!   load      the chain with the highest load factor (passenger-km over place-km of completed runs);
//!   denied    the chain with the most denied boardings (first-ride attribution);
//!   delay     the chain with the largest summed waiting time of its completed first riders;
//!   marginal  chains by estimated saved person-seconds per added bus-km, greedily within the
//!             budget: boardings x h/4 (random arrivals wait h/2; doubling the frequency halves it)
//!             plus denied boardings x h/2, with h the time-weighted base headway of the input.
//! The cost of upgrading a chain is the bus-km its high-frequency periods add to its base periods
//! (`ARTERIAL_BASE_PERIODS`, `ARTERIAL_HIGH_PERIODS` of the multimodal prepare, line lengths of the
//! report), whatever service the observed day ran. Without `@<bus_km>` the budget is the upgrade
//! cost of the load-factor chain. An empty choice means no upgrade (`arterial-base`). The saving
//! model of `marginal` is an uncalibrated planning heuristic, not an observed quantity.
use crate::core_error::{CoreError, CoreResult};
use crate::qim_mm_prepare::{departures, ARTERIAL_BASE_PERIODS, ARTERIAL_HIGH_PERIODS};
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
    /// Bus-km of the chain's lines under the base periods.
    pub base_bus_km: f64,
    /// Bus-km the high periods add to the base periods (the cost of the upgrade).
    pub upgrade_bus_km: f64,
}

/// Chain statistics from a day report (`report.multimodal.lines`, arterial lines `art-CC-f|b`).
pub fn chain_stats(report: &Value) -> CoreResult<Vec<ChainStat>> {
    let lines = report["multimodal"]["lines"].as_array().ok_or_else(|| bad("transit plan: report has no multimodal lines"))?;
    let (nb, nh) = (departures(&ARTERIAL_BASE_PERIODS).len() as f64, departures(&ARTERIAL_HIGH_PERIODS).len() as f64);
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
        e.base_bus_km += nb * len_km;
        e.upgrade_bus_km += (nh - nb) * len_km;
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

/// Apply a rule; returns the upgraded chains (ascending, possibly none) and the decision record.
pub fn select(rule: &str, stats: &[ChainStat], base_headway_s: f64) -> CoreResult<(Vec<u32>, Value)> {
    if stats.is_empty() {
        return Err(bad("transit plan: no chain"));
    }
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
        Some((r, b)) => {
            let x = b.parse::<f64>().map_err(|_| bad("transit plan budget: <rule>@<bus_km>"))?;
            if !(x.is_finite() && x >= 0.) {
                return Err(bad("transit plan budget: <rule>@<bus_km>"));
            }
            (r, Some(x))
        }
        None => (rule, None),
    };
    let budget = explicit.unwrap_or(lead.upgrade_bus_km);
    let greedy = |key: &dyn Fn(&ChainStat) -> f64| -> Vec<u32> {
        let mut v: Vec<&ChainStat> = stats.iter().filter(|s| s.upgrade_bus_km > 0.).collect();
        v.sort_by(|a, b| key(b).total_cmp(&key(a)).then(a.chain.cmp(&b.chain)));
        let (mut used, mut out) = (0., Vec::new());
        for s in v {
            if used + s.upgrade_bus_km <= budget + 1e-9 {
                used += s.upgrade_bus_km;
                out.push(s.chain);
            }
        }
        out
    };
    let h = base_headway_s;
    let chosen: Vec<u32> = match (rule, explicit) {
        ("load", Some(_)) => greedy(&lf),
        ("denied", Some(_)) => greedy(&|s: &ChainStat| s.denied),
        ("delay", Some(_)) => greedy(&|s: &ChainStat| s.wait_sum_s),
        ("load", None) => vec![lead.chain],
        ("denied", None) => vec![argmax(&|s: &ChainStat| s.denied).chain],
        ("delay", None) => vec![argmax(&|s: &ChainStat| s.wait_sum_s).chain],
        ("marginal", _) => greedy(&|s: &ChainStat| (s.boardings * h / 4. + s.denied * h / 2.) / s.upgrade_bus_km.max(1e-9)),
        _ => return Err(bad("transit plan rule: load | denied | delay | marginal, optionally @<bus_km>")),
    };
    let mut chosen = chosen;
    chosen.sort_unstable();
    let added: f64 = stats.iter().filter(|s| chosen.contains(&s.chain)).map(|s| s.upgrade_bus_km).sum();
    let rec = json!({"plan": PLAN_ID, "rule": rule, "chains": chosen, "added_bus_km": added, "budget_bus_km": budget,
        "budget_source": if explicit.is_some() { "explicit" } else { "upgrade cost of the load-factor chain" }, "base_headway_s": base_headway_s,
        "stats": stats.iter().map(|s| json!({"chain": s.chain, "load_factor": lf(s), "passenger_km": s.pass_km, "boardings": s.boardings,
            "denied": s.denied, "first_ride_wait_sum_s": s.wait_sum_s, "base_bus_km": s.base_bus_km, "upgrade_bus_km": s.upgrade_bus_km})).collect::<Vec<_>>()});
    Ok((chosen, rec))
}

/// Service id of an upgrade set (no chain: the base service).
pub fn service_id(chains: &[u32]) -> String {
    if chains.is_empty() {
        return "arterial-base".into();
    }
    format!("arterial-upgrade:{}", chains.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_pick_by_their_own_criterion_within_the_budget() {
        let s = |c, pass, place, b, d, w, k| ChainStat { chain: c, pass_km: pass, place_km: place, boardings: b, denied: d, wait_sum_s: w, base_bus_km: k, upgrade_bus_km: k };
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
    #[test]
    fn a_budget_below_every_chain_upgrades_nothing() {
        let s = |c, k| ChainStat { chain: c, pass_km: 1., place_km: 2., boardings: 10., denied: 1., wait_sum_s: 5., base_bus_km: k, upgrade_bus_km: k };
        let stats = vec![s(1, 300.), s(2, 200.)];
        for r in ["load@100", "denied@100", "delay@100", "marginal@100"] {
            let (c, rec) = select(r, &stats, 600.).unwrap();
            assert!(c.is_empty(), "{r}");
            assert_eq!(rec["added_bus_km"].as_f64(), Some(0.));
            assert_eq!(service_id(&c), "arterial-base");
        }
        assert!(select("load@x", &stats, 600.).is_err() && select("load@-1", &stats, 600.).is_err());
    }
    #[test]
    fn upgrade_cost_comes_from_the_design_not_the_observed_service() {
        // The same chain observed under the base and under the upgraded service costs the same.
        let (nb, nh) = (departures(&ARTERIAL_BASE_PERIODS).len() as f64, departures(&ARTERIAL_HIGH_PERIODS).len() as f64);
        assert!(nh > nb && nb > 0.);
        let rep = |runs: f64| json!({"multimodal": {"lines": [
            {"line": "art-01-f", "length_m": 10000., "passenger_km": 5., "runs_completed": runs, "capacity": 60., "boardings": 1., "denied_first_ride_attribution": 0., "first_ride_wait_sum_s": 0., "planned_bus_km": runs * 10.},
            {"line": "art-01-b", "length_m": 9000., "passenger_km": 5., "runs_completed": runs, "capacity": 60., "boardings": 1., "denied_first_ride_attribution": 0., "first_ride_wait_sum_s": 0., "planned_bus_km": runs * 9.}]}});
        let (a, b) = (chain_stats(&rep(nb)).unwrap(), chain_stats(&rep(nh)).unwrap());
        assert!((a[0].upgrade_bus_km - (nh - nb) * 19.).abs() < 1e-9 && (a[0].upgrade_bus_km - b[0].upgrade_bus_km).abs() < 1e-12);
        assert!((a[0].base_bus_km - nb * 19.).abs() < 1e-9);
    }
}
