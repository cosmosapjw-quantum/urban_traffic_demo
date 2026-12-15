//! Add opportunity stock to the shared baseline while keeping learned sparse deviations.
use super::{law_roundoff, require, Cal, R};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn quota(p: f64, j: f64, r: f64) -> f64 {
    (p * r).round().min(j - 0.25 * (0.2 * p).min(j))
}
pub fn run(old: &Value, fresh: &mut Value, prior_rate: f64, next_rate: f64) -> R<Value> {
    for k in [
        "link_ids",
        "route_arcs",
        "route_costs",
        "groups",
        "allowed_turns",
        "classes",
        "class_names",
        "incoming",
        "corridors",
        "corridor_routes",
        "windows",
        "signals",
        "depot_block_id",
        "depot_node_or_None",
    ] {
        require(
            old["static"][k] == fresh["static"][k],
            &format!("road scope changed: {k}"),
        )?;
    }
    for k in ["activities", "intrazonal_laws"] {
        require(
            law_roundoff(&old["static"][k], &fresh["static"][k]),
            &format!("activity support or law changed: {k}"),
        )?;
        fresh["static"][k] = old["static"][k].clone();
    }
    let a = Cal::read(&old["calendar"])?;
    let mut b = Cal::read(&fresh["calendar"])?;
    require(
        a.labels == b.labels,
        "fixed semantic support/registry changed",
    )?;
    require(
        a.homes()? == b.homes()? && a.config[0] == b.config[0] && a.config[2..] == b.config[2..],
        "fixed resident or other calendar config changed",
    )?;
    require(
        old["calendar"]["laws"] == fresh["calendar"]["laws"]
            && old["calendar"]["constants"] == fresh["calendar"]["constants"],
        "purpose laws changed",
    )?;
    let p = a.config[0];
    let j = a.target("work")?.4;
    let jp = b.target("work")?.4;
    require(
        j > 0. && jp >= j && j.fract() == 0. && jp.fract() == 0. && j >= 0.2 * p,
        "stock domain",
    )?;
    require(
        [prior_rate, next_rate]
            .iter()
            .all(|r| r.is_finite() && *r >= 0.075 && *r <= 0.225),
        "latent rate domain",
    )?;
    let school = 0.25 * (0.2 * p).min(j);
    require(
        school.fract() == 0. && p.fract() == 0. && (p / 2.).fract() == 0.,
        "integer quotas",
    )?;
    let work = (p / 2.).min(j);
    let workp = (p / 2.).min(jp);
    require(
        a.target("work")?.3 == work
            && b.target("work")?.3 == workp
            && a.target("school")?.3 == school
            && b.target("school")?.3 == school,
        "work/school cap",
    )?;
    let d0 = quota(p, j, prior_rate);
    let d1 = quota(p, jp, prior_rate);
    let d2 = quota(p, jp, next_rate);
    require(a.target("service")?.3 == d0, "prior service quota")?;
    let requested = (p * next_rate).round();
    require(
        workp + school + d2 <= p && p / 2. + school + requested <= p,
        "participation total",
    )?;
    let mut targets = b.targets.clone();
    let mut increments = BTreeMap::<usize, (f64, BTreeMap<usize, (f64, f64)>)>::new();
    require(a.targets.len() == b.targets.len(), "purpose count")?;
    for t in &mut targets {
        let o = a
            .targets
            .iter()
            .find(|x| x.0 == t.0)
            .ok_or("purpose absent")?;
        require(
            o.4 == j && t.4 == jp && o.5 == t.5 && a.profiles[o.2] == b.profiles[t.2],
            "target identity",
        )?;
        let orig: BTreeMap<_, _> = o.6.iter().copied().collect();
        let new: BTreeMap<_, _> = t.6.iter().copied().collect();
        require(
            orig.len() == o.6.len() && new.len() == t.6.len() && orig.keys().eq(new.keys()),
            "destination support changed",
        )?;
        let mut m = BTreeMap::new();
        for (&k, &v) in &orig {
            let d = new[&k] - v;
            require(
                d >= 0. && d.fract() == 0.,
                "negative/noninteger stock increment",
            )?;
            m.insert(k, (v, d));
        }
        require(
            (m.values().map(|(_, d)| d).sum::<f64>() - (jp - j)).abs() <= 1e-10 * jp,
            "stock increment sum",
        )?;
        increments.insert(t.0, (o.4, m));
        let prof = &a.profiles[o.1];
        t.1 = b
            .profiles
            .iter()
            .position(|v| v == prof)
            .unwrap_or_else(|| {
                b.profiles.push(prof.clone());
                b.profiles.len() - 1
            });
        if a.label(t.0)? == "\"service\"" {
            t.3 = d2;
        }
    }
    require(a.modes.len() == b.modes.len(), "mode support")?;
    let mut modes = b.modes.clone();
    for m in &mut modes {
        let o = a.modes.iter().find(|x| x.0 == m.0).ok_or("mode absent")?;
        require(
            o.1 == m.1 && o.3 == m.3 && o.4 == m.4 && o.2.is_finite() && o.2 > 0.,
            "mode metadata",
        )?;
        m.2 = o.2;
    }
    require(
        (modes.iter().map(|m| m.2).sum::<f64>() - 1.).abs() < 1e-10,
        "mode probability",
    )?;
    let homes = a.homes()?;
    let mut seen = std::collections::BTreeSet::new();
    let mut choices = Vec::with_capacity(a.choices.len());
    let mut max_row_residual: f64 = 0.;
    for (h, g, ds) in &a.choices {
        require(
            homes.contains_key(a.label(*h)?) && seen.insert((*h, *g)),
            "choice row identity",
        )?;
        let (scale, stock) = increments.get(g).ok_or("choice purpose")?;
        let mut delta = 0.;
        let mut residual = 0.;
        let mut row = Vec::with_capacity(ds.len());
        let mut dseen = std::collections::BTreeSet::new();
        for &(i, wt) in ds {
            let &(s, add) = stock.get(&i).ok_or("choice destination")?;
            require(
                wt.is_finite() && wt > 0. && dseen.insert(i),
                "invalid choice weight",
            )?;
            let new = wt + add;
            require(new.is_finite() && new > 0., "new weight")?;
            delta += wt - s;
            residual += new - (s + add);
            row.push((i, new));
        }
        require(
            delta.abs() <= 1e-10 * scale && residual.abs() <= 1e-10 * jp,
            "choice row normalization",
        )?;
        max_row_residual = max_row_residual.max(residual.abs());
        row.sort_by_key(|r| r.0);
        choices.push((*h, *g, row));
    }
    choices.sort_by_key(|r| (r.0, r.1));
    let stationary = usize::from(p / 2. + school + requested < p - 1e-8)
        + usize::from(p / 2. > workp + 1e-8)
        + usize::from(requested > d2 + 1e-8);
    for h in &mut b.homes {
        h.2 = stationary;
    }
    let old_t = a.excess()?;
    let c = &mut fresh["calendar"];
    c["homes"] = json!(b.homes);
    c["profiles"] = json!(b.profiles);
    c["targets"] = json!(targets);
    c["modes"] = json!(modes);
    c["destination_choice"] = json!(choices);
    c["config"][1] = json!((school + requested) / p);
    let t = Cal::read(c)?.excess()?;
    let factor = (workp / jp) / (work / j);
    let tol = 1e-10 * workp;
    require(t <= factor * old_t + tol, "supply surplus theorem")?;
    if work == j && workp == jp {
        require((t - old_t).abs() <= tol, "saturated surplus equality")?;
    }
    // Fresh freight stock-proportional weights: preserve total, report shift.
    let fr = |m: &Value| -> R<BTreeMap<String, f64>> {
        let a: Vec<(String, usize, f64)> =
            serde_json::from_value(m["calendar"]["freight"].clone())?;
        let mut out = BTreeMap::new();
        for (id, _, x) in a {
            require(
                x.is_finite() && x > 0. && out.insert(id, x).is_none(),
                "freight support",
            )?;
        }
        Ok(out)
    };
    let fa = fr(old)?;
    let fb = fr(fresh)?;
    require(
        fa.keys().eq(fb.keys())
            && (fa.values().sum::<f64>() - 1000.).abs() <= 1e-7
            && (fb.values().sum::<f64>() - 1000.).abs() <= 1e-7,
        "freight mass",
    )?;
    let freight_l1 = fa.iter().map(|(k, v)| (fb[k] - v).abs()).sum::<f64>();
    require(
        freight_l1 <= 2000. * (jp - j) / jp + 1e-7,
        "freight TV bound",
    )?;
    Ok(
        json!({"population_before":p,"population_after":p,"stock_before":j,"stock":jp,"added_jobs":jp-j,
        "work":workp,"work_before":work,"school":school,"service":d2,"service_before":d0,
        "service_requested":requested,"service_cap_loss":requested-d2,"rate_before":prior_rate,"rate_after":next_rate,
        "service_supply_delta":d1-d0,"service_rate_delta":d2-d1,"service_total_delta":d2-d0,
        "T_old":old_t,"T_new":t,"surplus_factor":factor,"conditional_tv_bound":(jp-j)/jp,
        "freight_L1_kg":freight_l1,"row_normalization_residual":max_row_residual,"transferred_rows":choices.len()}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quota_caps() {
        assert_eq!(quota(106000., 40000., 0.15), 15900.);
        assert_eq!(quota(106000., 41000., 0.15), 15900.);
    }
}
