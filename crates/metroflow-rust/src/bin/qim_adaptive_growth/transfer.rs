//! Fixed-support, label-keyed transport of learned choice factors.
use super::{num, require, R};
use serde_json::{json, Value};
use std::collections::BTreeMap;
type Home = (usize, f64, usize);
type Target = (usize, usize, usize, f64, f64, bool, Vec<(usize, f64)>);
type Mode = (usize, usize, f64, f64, bool);
type Choice = (usize, usize, Vec<(usize, f64)>);
type Profile = Vec<[f64; 3]>;

struct Cal {
    labels: Vec<String>,
    homes: Vec<Home>,
    targets: Vec<Target>,
    modes: Vec<Mode>,
    choices: Vec<Choice>,
    profiles: Vec<Profile>,
    config: Vec<f64>,
}
impl Cal {
    fn read(v: &Value) -> R<Self> {
        let c = Self {
            labels: serde_json::from_value(v["labels"].clone())?,
            homes: serde_json::from_value(v["homes"].clone())?,
            targets: serde_json::from_value(v["targets"].clone())?,
            modes: serde_json::from_value(v["modes"].clone())?,
            choices: serde_json::from_value(
                v.get("destination_choice").cloned().unwrap_or(json!([])),
            )?,
            profiles: serde_json::from_value(v["profiles"].clone())?,
            config: serde_json::from_value(v["config"].clone())?,
        };
        require(
            c.config.len() == 5 && c.config[0].is_finite() && c.config[0] > 0. && c.config[2] == 0.,
            "calendar domain",
        )?;
        require(
            c.labels
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                == c.labels.len(),
            "duplicate labels",
        )?;
        for (h, m, _) in &c.homes {
            c.label(*h)?;
            require(m.is_finite() && *m > 0., "home mass")?;
        }
        require(
            (c.homes.iter().map(|h| h.1).sum::<f64>() - c.config[0]).abs() <= 1e-8,
            "population census",
        )?;
        for (p, a, b, m, j, e, ds) in &c.targets {
            c.label(*p)?;
            require(
                !e && m.is_finite()
                    && *m > 0.
                    && j.is_finite()
                    && *j > 0.
                    && *a < c.profiles.len()
                    && *b < c.profiles.len(),
                "target domain",
            )?;
            require(
                ds.iter()
                    .all(|(d, w)| *d < c.labels.len() && w.is_finite() && *w > 0.)
                    && (ds.iter().map(|x| x.1).sum::<f64>() - j).abs() <= 1e-10 * j,
                "stock census",
            )?;
        }
        Ok(c)
    }
    fn label(&self, i: usize) -> R<&str> {
        Ok(self.labels.get(i).ok_or("invalid label index")?)
    }
    fn id(&self, name: &str) -> R<usize> {
        self.labels
            .iter()
            .position(|s| s == name)
            .ok_or_else(|| format!("label absent: {name}").into())
    }
    fn homes(&self) -> R<BTreeMap<String, f64>> {
        let mut m = BTreeMap::new();
        for h in &self.homes {
            require(
                m.insert(self.label(h.0)?.to_owned(), h.1).is_none(),
                "duplicate home",
            )?;
        }
        Ok(m)
    }
    fn target(&self, name: &str) -> R<&Target> {
        let id = self.id(&serde_json::to_string(name)?)?;
        let mut it = self.targets.iter().filter(|t| t.0 == id);
        let t = it.next().ok_or("target missing")?;
        require(it.next().is_none(), "duplicate target")?;
        Ok(t)
    }
    fn stock(&self, t: &Target) -> R<BTreeMap<String, f64>> {
        let mut m = BTreeMap::new();
        for (d, w) in &t.6 {
            require(
                m.insert(self.label(*d)?.to_owned(), *w).is_none(),
                "duplicate destination",
            )?;
        }
        Ok(m)
    }
    fn excess(&self) -> R<f64> {
        let t = self.target("work")?;
        let mut col: BTreeMap<usize, f64> = t.6.iter().map(|(d, w)| (*d, t.3 / t.4 * w)).collect();
        let stock: BTreeMap<usize, f64> = t.6.iter().copied().collect();
        let homes: BTreeMap<usize, f64> = self.homes.iter().map(|h| (h.0, h.1)).collect();
        for (h, g, ds) in &self.choices {
            if *g != t.0 {
                continue;
            }
            let mass = t.3 * homes.get(h).ok_or("unknown home")? / self.config[0];
            for (d, w) in ds {
                *col.get_mut(d).ok_or("unknown destination")? += mass * (w - stock[d]) / t.4;
            }
        }
        Ok(col.iter().map(|(d, v)| (v - stock[d]).max(0.)).sum())
    }
}
pub fn excess(v: &Value) -> R<f64> {
    Cal::read(&v["calendar"])?.excess()
}
// The snapshot generator repeats probability normalization. Only a tiny
// roundoff difference in a numeric leaf is permitted; copy the original law
// afterward so that the transported law, not an approximate one, is exact.
pub(super) fn law_roundoff(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (Some(x), Some(y)) = (x.as_f64(), y.as_f64()) else {
                return false;
            };
            x.is_finite()
                && y.is_finite()
                && (x - y).abs() <= 8. * f64::EPSILON * x.abs().max(y.abs()).max(1.)
        }
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| law_roundoff(a, b))
        }
        _ => a == b,
    }
}
pub fn transfer(
    old: &Value,
    fresh: &mut Value,
    day: &str,
    prior_rate: f64,
    next_rate: f64,
) -> R<Value> {
    transfer_impl(old, fresh, day, prior_rate, next_rate, false)
}
/// Full-Q04 extension: round mandatory aggregate quotas explicitly for arbitrary
/// integer population, preserving legacy fixed-increment transfer unchanged.
pub fn transfer_q04(old: &Value, fresh: &mut Value, day: &str, prior_rate: f64, next_rate: f64) -> R<Value> {
    transfer_impl(old, fresh, day, prior_rate, next_rate, true)
}
fn mandatory_quota(pop: f64, j: f64, w: f64, s: f64, share: f64, quantize: bool) -> (f64, f64) {
    let (work, school) = ((w * pop).min(j), share * (s * pop).min(j));
    if quantize { (work.round(), school.round()) } else { (work, school) }
}
fn transfer_impl(old: &Value, fresh: &mut Value, day: &str, prior_rate: f64, next_rate: f64, quantize_mandatory: bool) -> R<Value> {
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
    ] {
        require(
            old["static"][k] == fresh["static"][k],
            &format!("static scope changed: {k}"),
        )?;
    }
    for k in ["activities", "intrazonal_laws"] {
        require(
            law_roundoff(&old["static"][k], &fresh["static"][k]),
            &format!("law geometry or values changed: {k}"),
        )?;
        fresh["static"][k] = old["static"][k].clone();
    }
    let a = Cal::read(&old["calendar"])?;
    let mut b = Cal::read(&fresh["calendar"])?;
    let ah = a.homes()?;
    let bh = b.homes()?;
    require(
        ah.keys().eq(bh.keys()) && ah.iter().all(|(h, m)| bh[h] >= *m),
        "home support or monotone population violated",
    )?;
    let p = a.config[0];
    let pn = b.config[0];
    let (w, s, school_share) = match day {
        "weekday" => (0.5, 0.2, 0.25),
        "weekend" => (0.1, 0.4, 0.),
        _ => return Err("unknown day".into()),
    };
    let r0 = s * (1. - school_share);
    require(
        [prior_rate, next_rate]
            .iter()
            .all(|r| r.is_finite() && *r >= r0 / 2. && *r <= 1.5 * r0),
        "latent rate bound",
    )?;
    let j = b.target("work")?.4;
    let continuous = |p: f64, r: f64| (p * r).min(j - school_share * f64::min(s * p, j));
    // Historical mode admits only already integer mandatory quotas. Full-Q04
    // quantizes each aggregate first, then uses the integer shared service cap.
    if quantize_mandatory {
        require([p,pn,j].iter().all(|x| x.is_finite() && *x >= 0. && x.fract() == 0. && *x <= (1u64<<53) as f64), "integer population/stock for Q04 quota")?;
    } else {
        for pop in [p, pn] {
            for x in [f64::min(w * pop, j), school_share * f64::min(s * pop, j), j] {
                require((x-x.round()).abs() <= 1e-8, "noninteger work/school quota not in quantized slice")?;
            }
        }
    }
    let demand = |pop: f64, r: f64| {
        let (_, school) = mandatory_quota(pop, j, w, s, school_share, quantize_mandatory);
        (pop*r).round().min((j-school).round())
    };
    let requested = (pn * next_rate).round();
    let old_d = demand(p, prior_rate);
    require(
        (a.target("service")?.3 - old_d).abs() <= 1e-7,
        "prior declared service mismatch",
    )?;
    let d = demand(pn, next_rate);
    let intermediate = demand(pn, prior_rate);
    let dc = continuous(pn, next_rate);
    require(
        (d - dc).abs() <= 0.5 + 1e-8,
        "discrete participation residual",
    )?;
    let work_continuous = f64::min(w * pn, j);
    let school_continuous = school_share * f64::min(s * pn, j);
    require((b.target("work")?.3-work_continuous).abs() <= 1e-7, "work cap mismatch")?;
    if school_share > 0. {
        require((b.target("school")?.3-school_continuous).abs() <= 1e-7, "school demand mismatch")?;
    }
    let (bw, school) = mandatory_quota(pn, j, w, s, school_share, quantize_mandatory);
    let requested_work = if quantize_mandatory { (w*pn).round() } else { w*pn };
    require((bw-work_continuous).abs() <= 0.5+1e-8 && (school-school_continuous).abs() <= 0.5+1e-8, "mandatory quota quantization bound")?;
    if quantize_mandatory {
        let (aw, asc) = mandatory_quota(p,j,w,s,school_share,true);
        require((a.target("work")?.3-aw).abs() <= 1e-7, "prior rounded work quota")?;
        if school_share > 0. { require((a.target("school")?.3-asc).abs() <= 1e-7, "prior rounded school quota")?; }
    }
    require(bw+school+d <= pn+1e-8 && requested_work+school+requested <= pn+1e-8, "total participation exceeds population")?;
    require(a.targets.len() == b.targets.len(), "target support changed")?;
    let ids: BTreeMap<&str, usize> = b
        .labels
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    let remap = |i| -> R<usize> { Ok(*ids.get(a.label(i)?).ok_or("learned label missing")?) };
    let mut targets = b.targets.clone();
    for t in &mut targets {
        let name = b.label(t.0)?.to_owned();
        let o = a
            .targets
            .iter()
            .find(|o| a.label(o.0).ok() == Some(name.as_str()))
            .ok_or("purpose absent")?;
        require(
            a.stock(o)? == b.stock(t)? && o.4 == t.4 && a.profiles[o.2] == b.profiles[t.2],
            "opportunity stock or return law changed",
        )?;
        let prof = &a.profiles[o.1];
        let ix = b
            .profiles
            .iter()
            .position(|v| v == prof)
            .unwrap_or_else(|| {
                b.profiles.push(prof.clone());
                b.profiles.len() - 1
            });
        t.1 = ix;
        if name == "\"service\"" {
            t.3 = d;
        } else if quantize_mandatory && name == "\"work\"" {
            t.3 = bw;
        } else if quantize_mandatory && name == "\"school\"" {
            t.3 = school;
        }
    }
    let mut modes = b.modes.clone();
    require(modes.len() == a.modes.len(), "mode count changed")?;
    for m in &mut modes {
        let o = a
            .modes
            .iter()
            .find(|o| remap(o.0).ok() == Some(m.0))
            .ok_or("mode absent")?;
        require(
            remap(o.1)? == m.1 && o.3 == m.3 && o.4 == m.4,
            "mode metadata changed",
        )?;
        m.2 = o.2;
    }
    require(
        modes.iter().all(|m| m.2.is_finite() && m.2 > 0.)
            && (modes.iter().map(|m| m.2).sum::<f64>() - 1.).abs() < 1e-10,
        "mode probability",
    )?;
    let mut choices = Vec::with_capacity(a.choices.len());
    let mut seen = std::collections::BTreeSet::new();
    let stocks: BTreeMap<usize, BTreeMap<usize, f64>> = a
        .targets
        .iter()
        .map(|t| (t.0, t.6.iter().copied().collect()))
        .collect();
    for (h, g, ds) in &a.choices {
        require(
            ah.contains_key(a.label(*h)?) && seen.insert((*h, *g)),
            "unknown or duplicate choice row",
        )?;
        let stock = stocks.get(g).ok_or("unknown choice purpose")?;
        let mut delta = 0.;
        let mut dseen = std::collections::BTreeSet::new();
        let mut row = Vec::with_capacity(ds.len());
        for (i, wt) in ds {
            require(
                wt.is_finite() && *wt > 0. && dseen.insert(*i),
                "invalid learned weight",
            )?;
            delta += wt - stock.get(i).ok_or("unknown choice destination")?;
            row.push((remap(*i)?, *wt));
        }
        let scale = a.targets.iter().find(|t| t.0 == *g).unwrap().4;
        require(delta.abs() <= 1e-10 * scale, "learned row normalization")?;
        row.sort_by_key(|r| r.0);
        choices.push((remap(*h)?, remap(*g)?, row));
    }
    choices.sort_by_key(|r| (r.0, r.1));
    let stationary = usize::from(requested_work + school + requested < pn - 1e-8)
        + usize::from(requested_work > bw + 1e-8)
        + usize::from(requested > d + 1e-8);
    for h in &mut b.homes {
        h.2 = stationary;
    }
    let t_old = a.excess()?;
    let aw = a.target("work")?.3;
    let row_bound: f64 = bh
        .iter()
        .map(|(h, m)| (bw * m / pn - aw * ah[h] / p).max(0.))
        .sum();
    let coarse_bound = (bw - aw).max(0.) + bw * (pn - p) / pn;
    let c = &mut fresh["calendar"];
    c["homes"] = json!(b.homes);
    c["profiles"] = json!(b.profiles);
    c["targets"] = json!(targets);
    c["modes"] = json!(modes);
    c["destination_choice"] = json!(choices);
    c["config"][1] = json!((school + requested) / pn);
    let t_new = Cal::read(c)?.excess()?;
    let tol = 1e-10 * bw;
    require(
        t_new <= t_old + row_bound + tol && row_bound <= coarse_bound + tol,
        "growth capacity theorem residual",
    )?;
    Ok(
        json!({"mandatory_quota_mode":if quantize_mandatory {"q04-rounded-aggregate-v1"} else {"legacy-integer-slice"},"work_continuous":work_continuous,"school_continuous":school_continuous,"work_quantization_delta":bw-work_continuous,"school_quantization_delta":school-school_continuous,"population_before":p,"population_after":pn,"stock":j,"work":bw,"school":school,"service":d,"service_requested":requested,"service_requested_continuous":pn*next_rate,"service_continuous":dc,"service_quantization_delta":d-dc,"service_cap_loss":requested-d,"rate_before":prior_rate,"rate_after":next_rate,"service_mechanical_delta":intermediate-old_d,"service_rate_delta":d-intermediate,"service_total_delta":d-old_d,"T_old":t_old,"T_new":t_new,"row_bound":row_bound,"coarse_bound":coarse_bound,"transferred_rows":choices.len()}),
    )
}
pub fn total(v: &Value) -> R<f64> {
    Ok(Cal::read(&v["calendar"])?.targets.iter().map(|t| t.3).sum())
}
pub fn service_cost(acc: &Value) -> R<Option<f64>> {
    let mut n = 0.;
    let mut c = 0.;
    for r in acc["full"]["choice_by_purpose_od"]
        .as_array()
        .ok_or("missing OD choice ledger")?
    {
        if r[2] != "\"service\"" {
            continue;
        }
        let req = num(&r[3])?;
        let done = num(&r[4])?;
        let cost = num(&r[5])?;
        require(
            req.fract() == 0. && done.fract() == 0. && done <= req && cost <= done * 86400. + 1e-7,
            "invalid service observation",
        )?;
        n += req;
        c += cost + (req - done) * 86400.;
    }
    Ok(if n > 0. { Some(c / n) } else { None })
}
pub fn rate(r: f64, r0: f64, c: Option<f64>, anchor: f64) -> f64 {
    match c {
        None => r,
        Some(c) => 0.5 * r + 0.5 * (0.5 * r0 + r0 / (1. + ((c - anchor) / 7200.).exp())),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn law_roundoff_is_not_a_physical_change_permission() {
        assert!(law_roundoff(
            &json!([["same", 0.25]]),
            &json!([["same", 0.25 + f64::EPSILON]])
        ));
        assert!(!law_roundoff(
            &json!([["same", 0.25]]),
            &json!([["other", 0.25]])
        ));
        assert!(!law_roundoff(
            &json!([["same", 0.25]]),
            &json!([["same", 0.251]])
        ));
    }
    #[test]
    fn integer_capped_quota_rounding() {
        for cap in 0..20 {
            for k in 0..500 {
                let x = k as f64 / 17.;
                let c = cap as f64;
                assert!((x.round().min(c) - x.min(c)).abs() <= 0.5);
                assert!(x.round().min(c) <= c);
            }
        }
    }
    #[test]
    fn q04_arbitrary_integer_population_preserves_quota_bounds() {
        for pop in 103_000..103_041 {
            for (w,service,share) in [(0.5,0.2,0.25),(0.1,0.4,0.)] {
                let p=pop as f64; let j=40_000.;
                let (work,school)=mandatory_quota(p,j,w,service,share,true);
                assert_eq!(work.fract(),0.); assert_eq!(school.fract(),0.);
                assert!((work-(w*p).min(j)).abs()<=0.5);
                assert!((school-share*(service*p).min(j)).abs()<=0.5+1e-9);
                for rate in [service*(1.-share)/2.,service*(1.-share),1.5*service*(1.-share)] {
                    let request=(p*rate).round(); let quota=request.min(j-school);
                    let continuous=(p*rate).min(j-share*(service*p).min(j));
                    assert!(quota.fract()==0. && quota+school<=j);
                    assert!((quota-continuous).abs()<=0.5+1e-9);
                    assert!(work+school+quota<=p);
                }
            }
        }
        assert_eq!(mandatory_quota(103_010.,40_000.,0.5,0.2,0.25,true),(40_000.,5_151.));
        assert_eq!(mandatory_quota(103_010.,40_000.,0.5,0.2,0.25,false),(40_000.,5_150.5));
    }
    #[test]
    fn rate_bounds() {
        for c in [0., 7200., 86400.] {
            let r = rate(0.15, 0.15, Some(c), 7200.);
            assert!((0.075..=0.225).contains(&r));
        }
        assert!((rate(0.15, 0.15, Some(7200.), 7200.) - 0.15).abs() < 1e-15);
        assert_eq!(rate(0.15, 0.15, None, 7200.), 0.15);
        assert!(rate(0.15, 0.15, Some(0.), 7200.) > 0.15);
    }
}

#[path="supply_transfer.rs"]
mod supply_transfer;
pub(super) fn with_supply(old:&Value,fresh:&mut Value,prior_rate:f64,next_rate:f64)->R<Value>{
    supply_transfer::run(old,fresh,prior_rate,next_rate)
}
