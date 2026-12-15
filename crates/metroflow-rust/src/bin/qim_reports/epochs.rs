use super::AccurateSum;
use super::{
    read,
    resources::{complete, usage},
    R,
};
use _metroflow_rust::qim_luti::Stock;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
struct State {
    epoch: usize,
    #[serde(default)]
    services: Vec<String>,
    config: Value,
    stocks: Vec<Stock>,
    pending: u64,
}
#[derive(Deserialize)]
struct Access {
    full: Full,
    snapshots: Vec<Snapshot>,
}
#[derive(Deserialize)]
struct Snapshot {
    t: f64,
    resident_weighted_mean: Value,
}
#[derive(Deserialize)]
struct Full {
    rows: Vec<Row>,
    total_opportunities: f64,
    totals: Value,
    requests_by_release_hour: BTreeMap<String, [f64; 24]>,
}
#[derive(Deserialize)]
struct Row {
    residents: f64,
    no_observation: bool,
    completion_probability: Option<f64>,
    budget_probability: Option<[f64; 2]>,
    impedance_mean: Option<f64>,
}
#[derive(Deserialize)]
struct Day {
    multimodal: Multimodal,
    multimodal_realized: Value,
    car_travel_time_s: Value,
    #[serde(default)]
    product: Value,
    #[serde(default)]
    road_totals: Vec<Value>,
    #[serde(default)]
    series_per_minute: Vec<Vec<Value>>,
    #[serde(default)]
    vehicles: Value,
}
#[derive(Deserialize)]
struct Multimodal {
    lines: Vec<Line>,
    by_mode: Value,
    counters: Value,
    peak_active_runs: Value,
}
#[derive(Deserialize)]
struct Line {
    passenger_km: f64,
    runs_completed: f64,
    capacity: f64,
    length_m: f64,
}
#[derive(Deserialize)]
struct Decision {
    block: String,
    placed: u64,
    added_capacity: u64,
}
#[derive(Deserialize)]
struct Growth {
    placed: u64,
    pending: u64,
    projects: u64,
    added_capacity: u64,
    eligible_blocks: u64,
    offered: u64,
    decisions: Vec<Decision>,
    #[serde(default)]
    next_service: Value,
    #[serde(default)]
    transit_plan: Value,
}
type Population = BTreeMap<String, u64>;
fn sum(mut x: impl Iterator<Item = u64>) -> R<u64> {
    x.try_fold(0u64, |a, b| {
        a.checked_add(b)
            .ok_or_else(|| "person count overflow".into())
    })
}
fn optional<T: serde::de::DeserializeOwned>(path: &Path) -> R<Option<T>> {
    if path.try_exists().map_err(|e| e.to_string())? {
        read(path).map(Some)
    } else {
        Ok(None)
    }
}
fn stocks(s: &State) -> R<(Population, u64, u64, u64, u64)> {
    let (mut population, mut original, mut migrants, mut capacity, mut added) =
        (Population::new(), 0u64, 0u64, 0u64, 0u64);
    for b in &s.stocks {
        let residents = b
            .original
            .checked_add(b.inmigrants)
            .ok_or("stock overflow")?;
        original = original.checked_add(b.original).ok_or("stock overflow")?;
        migrants = migrants.checked_add(b.inmigrants).ok_or("stock overflow")?;
        added = added.checked_add(b.added).ok_or("stock overflow")?;
        capacity = capacity
            .checked_add(b.base_capacity)
            .and_then(|x| x.checked_add(b.added))
            .ok_or("stock overflow")?;
        if population.insert(b.id.clone(), residents).is_some() {
            return Err("duplicate stock".into());
        }
    }
    Ok((population, original, migrants, capacity, added))
}
fn decision(g: &Growth) -> R<Value> {
    let total = sum(g.decisions.iter().map(|d| d.placed))?;
    let h = if total > 0 {
        AccurateSum::of(
            g.decisions
                .iter()
                .map(|d| (d.placed as f64 / total as f64).powi(2)),
        )
    } else {
        0.0
    };
    let mut sorted = g.decisions.iter().collect::<Vec<_>>();
    sorted.sort_by_key(|d| std::cmp::Reverse(d.placed));
    let top = sorted
        .iter()
        .take(10)
        .map(|d| json!([d.block, d.placed, d.added_capacity]))
        .collect::<Vec<_>>();
    Ok(json!({
        "placed": g.placed,
        "pending": g.pending,
        "projects": g.projects,
        "eligible_blocks": g.eligible_blocks,
        "blocks_receiving": g.decisions.iter().filter(|d|d.placed>0).count(),
        "herfindahl": h,
        "top_blocks": top,
        "next_service": g.next_service,
        "transit_plan": g.transit_plan["chains"]}))
}
fn epoch(dir: &Path, s: &State, ledger: (u64, u64, u64, u64), d: Day, a: Access) -> R<Value> {
    let n = s.epoch;
    let (original, migrants, capacity, added) = ledger;
    let population = original
        .checked_add(migrants)
        .ok_or("population overflow")?;
    let mut weighted = [AccurateSum::default(); 3];
    let mut residents = 0.;
    for r in a.full.rows.iter().filter(|r| !r.no_observation) {
        let values = [
            r.completion_probability.ok_or("missing completion")?,
            r.budget_probability.ok_or("missing budget")?[0],
            r.impedance_mean.ok_or("missing impedance")?,
        ];
        for (dst, value) in weighted.iter_mut().zip(values) {
            dst.add(r.residents * value)
        }
        residents += r.residents;
    }
    let weighted = weighted.map(|x| x.value() / residents.max(1.));
    let mut hours = [0.; 24];
    for hs in a.full.requests_by_release_hour.values() {
        for (dst, x) in hours.iter_mut().zip(hs) {
            *dst += x
        }
    }
    let snap = a
        .snapshots
        .iter()
        .find(|s| (s.t - 28800.).abs() < 1e-6)
        .ok_or("missing morning access snapshot")?;
    let passenger = AccurateSum::of(d.multimodal.lines.iter().map(|l| l.passenger_km));
    let place = AccurateSum::of(
        d.multimodal
            .lines
            .iter()
            .map(|l| l.runs_completed * l.capacity * l.length_m / 1000.),
    );
    let tr = &d.multimodal.by_mode["transit"];
    let clock = usage(dir, &format!("day_{n}"))?;
    let step = usage(dir, &format!("step_{}", n + 1))?;
    let peak = d
        .series_per_minute
        .iter()
        .map(|r| r.get(1).and_then(Value::as_f64).ok_or("bad minute series"))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .reduce(f64::max);
    let totals = &a.full.totals;
    let service = s
        .services
        .get(n)
        .or_else(|| s.services.last())
        .map(String::as_str)
        .or_else(|| s.config["service"].as_str())
        .ok_or("missing service")?;
    let mut row = json!({
        "epoch": n,
        "service": service,
        "population": population,
        "persistent_residents": original,
        "inmigrants_placed": migrants,
        "pending_inmigrants": s.pending,
        "housing_capacity": capacity,
        "added_capacity_total": added,
        "occupancy": population as f64/capacity.max(1) as f64,
        "jobs": a.full.total_opportunities,
    "requested_outward":totals["requested"],
        "completed_outward": totals["completed"],
        "unreachable_outward": totals["unreachable"],
        "unfinished_outward": totals["unfinished"],
        "unsupported_outward": totals["unsupported"],
        "person_legs": d.product["person_legs"],
        "requests_peak_hour_share": hours.iter().copied().fold(0.,f64::max)/hours.iter().sum::<f64>().max(1.),
        "requests_by_hour": hours,
        "outward_by_mode": d.multimodal_realized["outward_by_mode"],
        "car_outward_mean_s": d.car_travel_time_s["outward_release_to_completion"]["mean"],
        "car_road_mean_s": d.car_travel_time_s["road_offer_to_exit"]["mean"],
        "expected_composite_city": snap.resident_weighted_mean["composite"],
        "realized_completion_probability": weighted[0],
        "realized_p1800": weighted[1],
        "realized_impedance_jobs": weighted[2]*a.full.total_opportunities,
    "transit":{"requested":tr["requested"],
        "completed": tr["completed"],
        "stranded": tr["stranded"],
        "unreachable": tr["unreachable"],
        "wait_s": tr["wait_s"],
        "door_to_door_s": tr["door_to_door_s"],
        "denied": d.multimodal.counters["denied_boardings"],
        "passenger_km": passenger,
        "load_factor": if place>0.{passenger/place}else{0.},
        "peak_active_runs": d.multimodal.peak_active_runs},
    "road":{"vehicles":d.vehicles},
        "source_wait_total_veh_s": d.road_totals.get(4),
        "peak_on_road": peak,
        "day_wall_s": clock.map(|u|u.wall),
        "day_rss_gib": clock.map(|u|u.rss),
        "step_wall_s": step.map(|u|u.wall),
        "step_rss_gib": step.map(|u|u.rss)});
    if n > 0 {
        if let Some(g) = optional::<Growth>(&dir.join(format!("summary_{n}.json")))? {
            row["growth_in"] = json!({
        "placed": g.placed,
        "pending": g.pending,
        "projects": g.projects,
        "added_capacity": g.added_capacity,
        "eligible_blocks": g.eligible_blocks,
        "offered": g.offered})
        }
    }
    if let Some(g) = optional::<Growth>(&dir.join(format!("summary_{}.json", n + 1)))? {
        row["decision_next"] = decision(&g)?
    }
    Ok(row)
}
pub fn campaigns(root: &Path, names: &[String]) -> R<Value> {
    let mut out = Map::new();
    let mut histories = BTreeMap::new();
    let mut twins = Map::new();
    for name in names {
        let dir = root.join(name);
        if Path::new(name)
            .file_name()
            .is_none_or(|v| v != Path::new(name).as_os_str())
            || out.contains_key(name)
        {
            return Err(format!("invalid or duplicate campaign {name}"));
        }
        let mut epochs = Vec::new();
        let mut history = Vec::new();
        let mut config = Value::Null;
        for n in 0.. {
            let Some(s) = optional::<State>(&dir.join(format!("state_{n}.json")))? else {
                break;
            };
            if s.epoch != n {
                return Err("state epoch mismatch".into());
            }
            if n == 0 {
                config = s.config.clone()
            }
            let (pop, o, m, c, h) = stocks(&s)?;
            if n < 10 {
                history.push(pop)
            }
            let paths = (
                dir.join(format!("day_{n}.json")),
                dir.join(format!("access_{n}.json")),
            );
            if paths.0.is_file() && paths.1.is_file() {
                epochs.push(epoch(
                    &dir,
                    &s,
                    (o, m, c, h),
                    read(&paths.0)?,
                    read(&paths.1)?,
                )?);
            }
        }
        out.insert(
            name.clone(),
            json!({"config":config,"epochs":epochs,"complete":complete(&dir)}),
        );
        histories.insert(name.clone(), history);
    }
    for (name, base) in &histories {
        if let Some(birth) = histories.get(&format!("{name}_birth")) {
            let mut rows = Vec::new();
            for (n, (a, b)) in base.iter().zip(birth).enumerate() {
                if a.keys().ne(b.keys()) {
                    return Err("different twin stock domains".into());
                }
                let diffs: Vec<_> = a
                    .values()
                    .zip(b.values())
                    .map(|(u, v)| u.abs_diff(*v))
                    .collect();
                rows.push(json!({"epoch":n,"residents_moved":sum(diffs.iter().copied())? as f64/2.,"blocks_differing":diffs.iter().filter(|&&d|d!=0).count()}))
            }
            twins.insert(name.clone(), json!(rows));
        }
    }
    Ok(json!({"campaigns":out,"twins":twins}))
}
