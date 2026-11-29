//! Terminal AKM2 observational synthesis; never a solver or product admission.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
type Result<T> = std::result::Result<T, String>;
const TICKS: u64 = 16;
const T: f64 = 120.;
const DWELL: u64 = 60 * TICKS;
const H: u64 = 1000 * TICKS;
const END: u64 = 1800 * TICKS;
const ID: &str = "akm2-p1-conditional-marked-clock-eta8-v0";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Leg {
    request_tick: u64,
    unsupported: Option<String>,
    carrier: Option<u64>,
    dispatch_tick: Option<u64>,
    done_tick: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Person {
    id: u64,
    mode: String,
    initial_away: bool,
    out: Leg,
    home: Leg,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Dispatch {
    carrier: u64,
    back: bool,
    mode: String,
    tick: u64,
    seats: usize,
    riders: Vec<u64>,
    done_tick: Option<u64>,
}
#[derive(Clone, Debug, Deserialize)]
struct Window {
    population: usize,
    persons: Vec<Person>,
    dispatches: Vec<Dispatch>,
    access: Value,
    final_access: Value,
    fleet: Value,
    completed_chains: usize,
    bus_completed_chains: usize,
}
fn near(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-10 * (1. + a.abs().max(b.abs()))
}
fn val(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| "missing finite value".into())
}
fn uint(v: &Value) -> Result<u64> {
    v.as_u64().ok_or_else(|| "missing integer".into())
}
fn arr(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or_else(|| "missing array".into())
}
fn require(b: bool, msg: &str) -> Result<()> {
    if b {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn hash(x: &[u8]) -> String {
    format!("{:x}", Sha256::digest(x))
}
fn benefit(l: &Leg, h: u64) -> Result<Option<f64>> {
    if l.done_tick.is_some_and(|d| d < l.request_tick)
        || l.unsupported.is_some() && l.done_tick.is_some()
    {
        return Err("unsupported or negative-age completion".into());
    }
    Ok(l.done_tick
        .filter(|&d| d < h)
        .map(|d| (-((d - l.request_tick) as f64 / TICKS as f64) / T).exp()))
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Score {
    population: usize,
    completed_legs: usize,
    complete_chains: usize,
    out_only: usize,
    neither: usize,
    leg_score: f64,
    chain_score: f64,
    oneway_loss: f64,
    imbalance_loss: f64,
    leg_completion: f64,
    chain_completion: f64,
    leg_quality: Option<f64>,
    chain_quality: Option<f64>,
    leg_effective_s: Option<f64>,
    chain_effective_s: Option<f64>,
}
fn chain_score(ps: &[Person], h: u64) -> Result<Score> {
    require(!ps.is_empty(), "empty score population")?;
    let (mut a, mut j, mut one, mut imb) = (0., 0., 0., 0.);
    let (mut both, mut only, mut neither) = (0usize, 0usize, 0usize);
    for p in ps {
        let x = benefit(&p.out, h)?;
        let y = benefit(&p.home, h)?;
        let u = x.unwrap_or(0.);
        let v = y.unwrap_or(0.);
        a += u + v;
        match (x, y) {
            (Some(_), Some(_)) => {
                both += 1;
                j += u.sqrt() * v.sqrt();
                imb += (u.sqrt() - v.sqrt()).powi(2);
            }
            (Some(_), None) => {
                only += 1;
                one += u;
            }
            (None, None) => neither += 1,
            (None, Some(_)) => return Err("return without completed parent".into()),
        }
    }
    let n = ps.len();
    let d = n as f64;
    let c = 2 * both + only;
    a /= 2. * d;
    j /= d;
    one /= 2. * d;
    imb /= 2. * d;
    let p = c as f64 / (2. * d);
    let r = both as f64 / d;
    require(
        near(a - j, one + imb) && j <= a + 1e-12 && a <= p + 1e-12 && j <= r + 1e-12 && r <= p,
        "chain identity",
    )?;
    Ok(Score {
        population: n,
        completed_legs: c,
        complete_chains: both,
        out_only: only,
        neither,
        leg_score: a,
        chain_score: j,
        oneway_loss: one,
        imbalance_loss: imb,
        leg_completion: p,
        chain_completion: r,
        leg_quality: (p > 0.).then(|| a / p),
        chain_quality: (r > 0.).then(|| j / r),
        leg_effective_s: (a > 0.).then(|| -T * a.ln()),
        chain_effective_s: (j > 0.).then(|| -T * j.ln()),
    })
}
#[cfg(test)]
mod chain_tests {
    use super::*;
    fn leg(done: Option<u64>) -> Leg {
        Leg {
            request_tick: 0,
            unsupported: None,
            carrier: None,
            dispatch_tick: None,
            done_tick: done,
        }
    }
    #[test]
    fn equal_leg_score_different_chain_and_exact_gap() {
        let a = Person {
            id: 0,
            mode: "Car".into(),
            initial_away: false,
            out: leg(Some(0)),
            home: leg(None),
        };
        let mut b = a.clone();
        b.id = 1;
        let s = chain_score(&[a.clone(), b.clone()], H).unwrap();
        assert_eq!((s.leg_score, s.chain_score, s.oneway_loss), (0.5, 0., 0.5));
        let mut c = a;
        c.home = leg(Some(0));
        b.out = leg(None);
        let t = chain_score(&[c, b], H).unwrap();
        assert_eq!((t.leg_score, t.chain_score, t.oneway_loss), (0.5, 0.5, 0.));
        assert_eq!(s.chain_effective_s, None);
    }
    #[test]
    fn empty_and_return_without_outward_rejected() {
        assert!(chain_score(&[], H).is_err());
        let p = Person {
            id: 0,
            mode: "Bus".into(),
            initial_away: false,
            out: leg(None),
            home: leg(Some(0)),
        };
        assert!(chain_score(&[p], H).is_err());
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SeatCut {
    eligible_parents: usize,
    seat_capacity: usize,
    capacity_upper: usize,
    dispatch_upper: usize,
    arrival_upper: usize,
    boarded: usize,
    completed: usize,
    capacity_deficit: usize,
    timing_deficit: usize,
    policy_gap: usize,
    boarded_not_completed: usize,
    absent_return_service: bool,
    conditional_on_actual_parent_and_run_times: bool,
}
fn suffix_max(ready: &[u64], runs: &[(u64, usize)]) -> usize {
    let mut r = ready.to_vec();
    r.sort_unstable();
    let mut s = runs.to_vec();
    s.sort_unstable();
    let (mut available, mut assigned, mut pos) = (0usize, 0usize, 0usize);
    for (t, c) in s {
        while pos < r.len() && r[pos] <= t {
            available += 1;
            pos += 1;
        }
        let n = available.min(c);
        available -= n;
        assigned += n;
    }
    assigned
}
fn cut(w: &Window, h: u64) -> Result<SeatCut> {
    let mut ready = BTreeMap::new();
    for p in &w.persons {
        if p.mode == "Bus" && p.out.done_tick.is_some_and(|d| d < h) {
            require(!p.initial_away, "prior away completed outward")?;
            require(
                p.home
                    .unsupported
                    .as_deref()
                    .is_none_or(|s| s == "NO_RETURN_SERVICE"),
                "unexpected return support",
            )?;
            ready.insert(
                p.id,
                p.home.request_tick.max(
                    p.out
                        .done_tick
                        .unwrap()
                        .checked_add(DWELL)
                        .ok_or("dwell overflow")?,
                ),
            );
        }
    }
    let mut runs = vec![];
    let mut arriving = vec![];
    let mut riders = BTreeSet::new();
    let mut completed = 0;
    for d in w
        .dispatches
        .iter()
        .filter(|d| d.mode == "Bus" && d.back && d.tick < h)
    {
        require(d.riders.len() <= d.seats, "seat overflow")?;
        runs.push((d.tick, d.seats));
        let done = d.done_tick.is_some_and(|t| t < h);
        if done {
            arriving.push((d.tick, d.seats));
        }
        for i in &d.riders {
            require(
                ready.get(i).is_some_and(|&r| r <= d.tick) && riders.insert(*i),
                "invalid return boarding",
            )?;
            let p = w.persons.get(*i as usize).ok_or("rider absent")?;
            require(
                p.id == *i
                    && p.home.carrier == Some(d.carrier)
                    && p.home.dispatch_tick == Some(d.tick)
                    && p.home.done_tick == d.done_tick,
                "return carrier identity",
            )?;
            if done {
                completed += 1;
            }
        }
    }
    let n = ready.len();
    let r: Vec<_> = ready.values().copied().collect();
    let c = runs.iter().map(|x| x.1).sum::<usize>();
    let e = n.min(c);
    let m = suffix_max(&r, &runs);
    let a = suffix_max(&r, &arriving);
    let b = riders.len();
    require(
        m <= e && b <= m && completed <= b && completed <= a,
        "return cut violated",
    )?;
    if h == END {
        require(
            b == m,
            "chronological boarding not optimal on frozen ready history",
        )?;
    }
    Ok(SeatCut {
        eligible_parents: n,
        seat_capacity: c,
        capacity_upper: e,
        dispatch_upper: m,
        arrival_upper: a,
        boarded: b,
        completed,
        capacity_deficit: n - e,
        timing_deficit: e - m,
        policy_gap: m - b,
        boarded_not_completed: b - completed,
        absent_return_service: runs.is_empty(),
        conditional_on_actual_parent_and_run_times: true,
    })
}
#[cfg(test)]
mod cut_tests {
    use super::*;
    #[test]
    fn suffix_cut_distinguishes_total_seats_and_timing() {
        assert_eq!(suffix_max(&[1, 3, 3, 9], &[(2, 2), (4, 2)]), 3);
        assert_eq!(suffix_max(&[5], &[]), 0);
        assert_eq!(suffix_max(&[], &[(0, 10)]), 0);
        assert_eq!(suffix_max(&[1, 1, 2], &[(1, 1), (1, 2)]), 2);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Observation {
    cutoff_s: u64,
    score: Score,
    by_mode: BTreeMap<String, Score>,
    return_cut: SeatCut,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct GrowthCheck {
    observed_stamp_s: f64,
    update_s: f64,
    placed_before: u64,
    placed_after: u64,
    pending_before: u64,
    pending_after: u64,
    actual_leg_eligible: bool,
    retrospective_chain_eligible: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct WindowResult {
    dataset: String,
    spec: Value,
    epoch: usize,
    at_cutoff: Observation,
    at_end: Observation,
    pending_carriers: u64,
    resident_carriers: u64,
    physical_drained: bool,
    growth: Option<GrowthCheck>,
}
fn observe(w: &Window, h: u64) -> Result<Observation> {
    let score = chain_score(&w.persons, h)?;
    require(w.population == score.population, "population mismatch")?;
    let old = if h == H { &w.access } else { &w.final_access };
    require(
        uint(&old["requested"])? == 2 * w.population as u64
            && uint(&old["completed"])? == score.completed_legs as u64
            && near(val(&old["realized"])?, score.leg_score),
        "archived leg score mismatch",
    )?;
    if h == END {
        require(
            w.completed_chains == score.complete_chains,
            "chain count mismatch",
        )?;
    }
    let mut groups = BTreeMap::new();
    for m in ["Car", "Bus", "Noncar"] {
        let ps: Vec<_> = w.persons.iter().filter(|p| p.mode == m).cloned().collect();
        if !ps.is_empty() {
            groups.insert(m.to_owned(), chain_score(&ps, h)?);
        }
    }
    require(
        groups.values().map(|s| s.population).sum::<usize>() == w.population,
        "unknown mode",
    )?;
    require(
        groups.values().map(|s| s.completed_legs).sum::<usize>() == score.completed_legs,
        "mode leg ledger mismatch",
    )?;
    require(
        groups.values().map(|s| s.complete_chains).sum::<usize>() == score.complete_chains,
        "mode chain ledger mismatch",
    )?;
    require(
        near(
            groups
                .values()
                .map(|s| s.chain_score * s.population as f64)
                .sum::<f64>()
                / w.population as f64,
            score.chain_score,
        ),
        "weighted mode chain mismatch",
    )?;
    let return_cut = cut(w, h)?;
    require(
        groups.get("Bus").map_or(0, |s| s.complete_chains) == return_cut.completed,
        "bus arrival and chain ledger mismatch",
    )?;
    if h == END {
        require(
            w.bus_completed_chains == return_cut.completed,
            "archived bus chain count",
        )?;
    }
    Ok(Observation {
        cutoff_s: h / TICKS,
        score,
        by_mode: groups,
        return_cut,
    })
}
fn analyze_window(
    dataset: &str,
    spec: &Value,
    index: usize,
    raw: &Value,
    epoch: Option<&Value>,
) -> Result<WindowResult> {
    let w: Window = serde_json::from_value(raw.clone()).map_err(|e| e.to_string())?;
    require(w.persons.len() == w.population, "person cardinality")?;
    let ds: BTreeMap<_, _> = w.dispatches.iter().map(|d| (d.carrier, d)).collect();
    require(ds.len() == w.dispatches.len(), "duplicate physical carrier")?;
    for (i, p) in w.persons.iter().enumerate() {
        require(p.id == i as u64, "owner identity")?;
        for (back, l) in [(false, &p.out), (true, &p.home)] {
            if let Some(c) = l.carrier {
                let d = ds.get(&c).ok_or("missing physical carrier")?;
                require(
                    d.back == back
                        && d.mode == p.mode
                        && d.riders.contains(&p.id)
                        && l.dispatch_tick == Some(d.tick)
                        && l.done_tick == d.done_tick
                        && l.request_tick <= d.tick,
                    "leg carrier mismatch",
                )?;
                if back {
                    require(
                        p.out
                            .done_tick
                            .is_some_and(|x| x.checked_add(DWELL).is_some_and(|t| t <= d.tick)),
                        "parent dwell constraint",
                    )?;
                }
            } else {
                require(
                    l.dispatch_tick.is_none() && l.done_tick.is_none(),
                    "completion without carrier",
                )?;
            }
            if l.unsupported.is_some() {
                require(l.carrier.is_none(), "unsupported carrier")?;
            }
        }
        if p.initial_away {
            require(
                p.out.carrier.is_none() && p.home.carrier.is_none(),
                "prior away reset",
            )?;
        }
    }
    for d in &w.dispatches {
        require(
            d.riders.len() <= d.seats
                && d.riders.iter().collect::<BTreeSet<_>>().len() == d.riders.len(),
            "invalid manifest",
        )?;
        for &id in &d.riders {
            let p = w
                .persons
                .get(id as usize)
                .ok_or("manifest person missing")?;
            let l = if d.back { &p.home } else { &p.out };
            require(
                p.mode == d.mode && l.carrier == Some(d.carrier),
                "orphan manifest rider",
            )?;
        }
    }
    let at_cutoff = observe(&w, H)?;
    let at_end = observe(&w, END)?;
    let last = arr(&w.fleet["samples"])?
        .last()
        .ok_or("missing final fleet state")?;
    let pending = uint(&last["pending"])?;
    let resident = uint(&last["resident"])?;
    let released = uint(&last["released"])?;
    let completed = uint(&last["completed"])?;
    require(
        released == pending + resident + completed && released == ds.len() as u64,
        "physical carrier ledger",
    )?;
    let drained = pending + resident == 0;
    require(w.fleet["drained"] == drained, "fleet drain mismatch")?;
    let growth = if let Some(e) = epoch.filter(|x| !x["after"].is_null()) {
        let before = &e["before"];
        let after = &e["after"];
        let pb = arr(&before["allocations"])?
            .iter()
            .map(uint)
            .collect::<Result<Vec<_>>>()?
            .iter()
            .sum::<u64>();
        let pa = arr(&after["allocations"])?
            .iter()
            .map(uint)
            .collect::<Result<Vec<_>>>()?
            .iter()
            .sum::<u64>();
        let qb = uint(&before["pending_increment"])?;
        let qa = uint(&after["pending_increment"])?;
        let stamp = val(&e["observed"]["stamp_s"])?;
        let update = val(&after["epoch_s"])?;
        require(
            stamp < update && drained && pb == w.population as u64 && pb + qb + 12 == pa + qa,
            "growth ledger or lag mismatch",
        )?;
        let a = at_cutoff.score.leg_effective_s;
        let j = at_cutoff.score.chain_effective_s;
        let actual = a.is_some_and(|x| x <= 120.);
        let hypothetical = j.is_some_and(|x| x <= 120.);
        require(!hypothetical || actual, "chain threshold implication")?;
        require(
            near(
                val(&e["observed"]["costs"][0][1])?,
                a.ok_or("no finite archived cost")?,
            ),
            "growth not bound to leg prefix",
        )?;
        Some(GrowthCheck {
            observed_stamp_s: stamp,
            update_s: update,
            placed_before: pb,
            placed_after: pa,
            pending_before: qb,
            pending_after: qa,
            actual_leg_eligible: actual,
            retrospective_chain_eligible: hypothetical,
        })
    } else {
        None
    };
    Ok(WindowResult {
        dataset: dataset.into(),
        spec: spec.clone(),
        epoch: index,
        at_cutoff,
        at_end,
        pending_carriers: pending,
        resident_carriers: resident,
        physical_drained: drained,
        growth,
    })
}

#[path = "terminal_synthesis_pins.rs"]
mod pins;
fn load(root: &Path) -> Result<(BTreeMap<String, Value>, Vec<Value>)> {
    let mut data = BTreeMap::new();
    let mut sources = vec![];
    for &(p, expected) in pins::PINS {
        let raw = std::fs::read(root.join(p)).map_err(|e| format!("{p}: {e}"))?;
        require(
            hash(&raw) == expected,
            &format!("source identity mismatch: {p}"),
        )?;
        sources.push(json!({"path":p,"sha256":expected,"bytes":raw.len()}));
        if p.ends_with(".json") {
            data.insert(
                p.into(),
                serde_json::from_slice(&raw).map_err(|e| format!("{p}: {e}"))?,
            );
        }
    }
    Ok((data, sources))
}
fn input<'a>(d: &'a BTreeMap<String, Value>, folder: &str, file: &str) -> Result<&'a Value> {
    d.get(&format!("artifacts/{folder}/{file}"))
        .ok_or_else(|| format!("missing input {folder}/{file}"))
}
const GCM: &str = "akm2_gap_clock_20261129";
const G04: &str = "akm2_g04_pair_dynamics_20261129";
const G05: &str = "akm2_g05_certified_transport_20261129";
const G06: &str = "akm2_g06_service_certificate_20261129";
const G07: &str = "akm2_g07_finite_information_luti_20261129";
const G08: &str = "akm2_g08_marked_clock_selection_20261129";
const G09: &str = "akm2_g09_p1_activity_integration_20261129";
const G10: &str = "akm2_g10_heldout_scale_20261129";
const G11: &str = "akm2_g11_terminal_synthesis_20261129";
fn windows(d: &BTreeMap<String, Value>) -> Result<Vec<WindowResult>> {
    let mut out = vec![];
    for (folder, file, label, n) in [
        (G09, "C07_lab.json", "G09", 12),
        (G10, "C07_heldout.json", "G10_HELDOUT", 14),
    ] {
        let raw = input(d, folder, file)?;
        require(arr(&raw["cases"])?.len() == n, "case matrix shape")?;
        for c in arr(&raw["cases"])? {
            require(
                c["status"] == "EXECUTED_FOR_RESEARCH",
                "unreached held-out case",
            )?;
            let spec = if label == "G09" {
                &c["config"]
            } else {
                &c["spec"]
            };
            let epochs = arr(&c["case"]["epochs"])?;
            require(epochs.len() == 3, "epoch cardinality")?;
            for (i, e) in epochs.iter().enumerate() {
                let raw = if label == "G09" {
                    &e["window"]
                } else {
                    &e["window"]["data"]
                };
                let w = analyze_window(label, spec, i, raw, Some(e))?;
                require(w.physical_drained, "unexpected held-out undrained")?;
                out.push(w);
            }
        }
    }
    for n in [48, 192, 768, 3072] {
        let raw = input(d, G10, &format!("C07_stress_{n}.json"))?;
        require(
            raw["population"] == n && raw["status"] == "EXECUTED_FOR_RESEARCH",
            "stress shape",
        )?;
        let w = analyze_window(
            "G10_STRESS",
            &raw["window"]["spec"],
            0,
            &raw["window"]["data"],
            None,
        )?;
        out.push(w);
    }
    require(out.len() == 82, "window count")?;
    Ok(out)
}

fn quality_delta(p: f64, q: Option<f64>, r: f64, s: Option<f64>) -> Result<Value> {
    if let (Some(q), Some(s)) = (q, s) {
        let count = (r - p) * (s + q) / 2.;
        let quality = (s - q) * (r + p) / 2.;
        require(
            near(count + quality, r * s - p * q),
            "bilinear decomposition",
        )?;
        Ok(json!({"completion_component":count,"quality_component":quality,"total":r*s-p*q}))
    } else {
        Ok(Value::Null)
    }
}
fn comparisons(rows: &[WindowResult]) -> Result<Vec<Value>> {
    let mut out = vec![];
    for a in rows
        .iter()
        .filter(|w| w.dataset == "G09" && w.spec["service"] == "OutOnly")
    {
        let b = rows
            .iter()
            .find(|w| {
                w.dataset == "G09"
                    && w.spec["service"] == "Paired"
                    && w.spec["information"] == a.spec["information"]
                    && w.spec["step_ticks"] == a.spec["step_ticks"]
                    && w.epoch == a.epoch
            })
            .ok_or("paired comparator absent")?;
        let x = &a.at_cutoff.score;
        let y = &b.at_cutoff.score;
        require(
            x.population == y.population,
            "unmatched comparison population",
        )?;
        let leg = quality_delta(
            x.leg_completion,
            x.leg_quality,
            y.leg_completion,
            y.leg_quality,
        )?;
        let chain = quality_delta(
            x.chain_completion,
            x.chain_quality,
            y.chain_completion,
            y.chain_quality,
        )?;
        if !leg.is_null() {
            require(
                near(val(&leg["total"])?, y.leg_score - x.leg_score),
                "leg decomposition mismatch",
            )?;
        }
        if !chain.is_null() {
            require(
                near(val(&chain["total"])?, y.chain_score - x.chain_score),
                "chain decomposition mismatch",
            )?;
        }
        out.push(json!({"reference":a.spec,"comparison":b.spec,"epoch":a.epoch,"population":x.population,
            "leg_delta":y.leg_score-x.leg_score,"chain_delta":y.chain_score-x.chain_score,"leg_decomposition":leg,"chain_decomposition":chain,
            "scope":"same requested IDs; history/location may differ; descriptive, not causal attribution"}));
    }
    require(out.len() == 18, "paired comparison count")?;
    Ok(out)
}
fn original(d: &BTreeMap<String, Value>) -> Result<Value> {
    let r = input(d, G06, "C07_service.json")?;
    let o = &r["original"];
    let b = &r["original_all_mode_bound"];
    let q = uint(&r["quanta_per_person"])?;
    let n = uint(&o["bus_person_demand_q"])?;
    let c = uint(&o["parent_aware_fixed_ceiling_q"])?;
    require(
        q > 0
            && n > 0
            && c <= n
            && uint(&o["full_bus_activity_chain_ceiling_q"])? == 0
            && uint(&o["reverse_od_count"])? == 0,
        "original service bound",
    )?;
    let upper = val(&b["optimistic_completion_ceiling"][0])?;
    let requested = val(&b["requested"][0])?;
    let lower = val(&b["uncompleted_lower_bound"][0])?;
    require(
        near(upper + lower, requested) && near(c as f64 / q as f64, val(&b["bus_person_ceiling"])?),
        "original unit ledger",
    )?;
    let bus = c as f64 / n as f64;
    Ok(
        json!({"manifest_sha256":r["manifest_sha256"],"original_calendar_legs":r["calendar_legs"],
        "unsupported_legs":r["source_unsupported_legs_native"],"original_all_mode_bound":b,
        "bus_person_demand_q":n,"bus_parent_ceiling_q":c,"quanta_per_person":q,
        "bus_leg_score_upper":bus,"bus_chain_score_upper":0.,"all_person_leg_score_upper":upper/requested,
        "hypothetical_bus_effective_cost_lower_s_T120":(bus>0.).then(||-T*bus.ln()),
        "conditional_alternative_separate":r["alternative_bus_intent_ledger"],
        "scope":"necessary static support ceilings under original direct registry, nonnegative ages; not observed city access or completion"}),
    )
}
