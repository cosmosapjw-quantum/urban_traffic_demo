//! Numerical reductions formerly performed by the LUTI report frontends.
mod adapter;

use serde::Deserialize;
use serde_json::{json, Value};
use std::{error::Error, fs, io::BufReader, path::Path};
pub(super) type Result<T> = std::result::Result<T, Box<dyn Error>>;

pub(super) fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Result<T> {
    Ok(serde_json::from_reader(BufReader::new(fs::File::open(p)?))?)
}

#[derive(Deserialize)]
struct Report {
    model_identity: String,
    multimodal: Multimodal,
    #[serde(default)]
    product: Value,
    #[serde(default)]
    persons: Value,
    car_travel_time_s: Value,
}

#[derive(Deserialize)]
struct Multimodal {
    by_mode: Value,
    counters: Value,
    peak_active_runs: u64,
    runs: u64,
    bus_legs_on_detour: Option<u64>,
    detour_legs_available: Option<u64>,
    lines: Vec<Line>,
}

#[derive(Deserialize)]
struct Line {
    passenger_km: f64,
    runs_completed: u64,
    capacity: f64,
    length_m: f64,
    #[serde(default)]
    planned_bus_km: f64,
    #[serde(default)]
    actual_bus_km: f64,
    #[serde(default)]
    stranded_after_last_run: f64,
    late_at_last_stop_s: Option<Value>,
}

fn time_field<'a>(text: &'a str, label: &str) -> Result<&'a str> {
    text.lines()
        .find(|l| l.trim_start().starts_with(label))
        .and_then(|l| l.split_whitespace().last())
        .ok_or_else(|| format!("missing GNU time field: {label}").into())
}

/// Neumaier summation reproduces the report's Python 3.12 finite-float sums.
/// The line order is the native receipt order.
#[derive(Default)]
struct Total {
    sum: f64,
    correction: f64,
}
impl Total {
    fn add(&mut self, x: f64) {
        let t = self.sum + x;
        self.correction += if self.sum.abs() >= x.abs() {
            (self.sum - t) + x
        } else {
            (x - t) + self.sum
        };
        self.sum = t;
    }
    fn value(&self) -> f64 {
        self.sum + self.correction
    }
}

fn transit(p: &Path) -> Result<Value> {
    let report: Report = read(p)?;
    let mm = &report.multimodal;
    let tr = mm.by_mode.get("transit").ok_or("missing transit mode")?;
    for key in [
        "requested",
        "completed",
        "completion_of_requested",
        "stranded",
        "unreachable",
        "unfinished",
        "door_to_door_s",
    ] {
        tr.get(key)
            .ok_or_else(|| format!("missing transit.{key}"))?;
    }
    mm.counters
        .get("denied_boardings")
        .ok_or("missing denied_boardings")?;
    report.car_travel_time_s["outward_release_to_completion"]
        .get("mean")
        .ok_or("missing outward car mean")?;
    let mut completed = 0_u64;
    let [mut pk, mut place, mut late, mut planned, mut actual, mut stranded] =
        std::array::from_fn(|_| Total::default());
    for line in &mm.lines {
        let n = line.runs_completed;
        completed = completed.checked_add(n).ok_or("run count overflow")?;
        pk.add(line.passenger_km);
        place.add(n as f64 * line.capacity * line.length_m / 1000.0);
        late.add(
            line.late_at_last_stop_s
                .as_ref()
                .and_then(|x| x["mean"].as_f64())
                .unwrap_or(0.0)
                * n as f64,
        );
        planned.add(line.planned_bus_km);
        actual.add(line.actual_bus_km);
        stranded.add(line.stranded_after_last_run);
    }
    let [pk, place, late, planned, actual, stranded] =
        [pk, place, late, planned, actual, stranded].map(|s| s.value());
    let time = fs::read_to_string(p.with_extension("time"))?;
    let wall = time_field(&time, "Elapsed (wall clock)")?;
    let rss = time_field(&time, "Maximum resident set size (kbytes)")?.parse::<u64>()?;
    let persons: Option<f64> = report.persons["completed"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|x| x.as_f64().ok_or("invalid completed-person count"))
                .sum::<std::result::Result<f64, _>>()
        })
        .transpose()?;
    let name = p
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("invalid receipt name")?;
    let id = &report.model_identity;
    let start = id.char_indices().rev().nth(59).map_or(0, |(i, _)| i);
    let mut row = json!({"run":name, "identity_tail": &id[start..],
        "transit_requested":tr["requested"], "transit_completed":tr["completed"],
        "completion":tr["completion_of_requested"], "wait_mean_s":tr["wait_s"]["mean"],
        "wait_p95_s":tr["wait_s"]["p95"], "wait_incl_unfinished_mean_s":tr["wait_incl_unfinished_s"]["mean"],
        "wait_incl_unfinished_p95_s":tr["wait_incl_unfinished_s"]["p95"],
        "door_to_door_mean_s":tr["door_to_door_s"]["mean"], "door_to_door_p95_s":tr["door_to_door_s"]["p95"],
        "denied_boardings":mm.counters["denied_boardings"], "persons_denied":tr["persons_denied_at_least_once"],
        "stranded":tr["stranded"], "stranded_after_last_run":stranded,
        "unreachable":tr["unreachable"], "unfinished":tr["unfinished"],
        "planned_bus_km":planned, "actual_bus_km":actual, "peak_active_runs":mm.peak_active_runs,
        "passenger_km":pk, "load_factor":if place > 0.0 {pk/place} else {0.0},
        "runs":mm.runs, "runs_completed":completed, "late_last_stop_mean_s":late/completed.max(1) as f64,
        "bus_legs_on_detour":mm.bus_legs_on_detour, "detour_legs_available":mm.detour_legs_available,
        "persons_completed_all_modes":persons, "car_outward_mean_s":report.car_travel_time_s["outward_release_to_completion"]["mean"],
        "wall":wall, "rss_gib":rss as f64 / 1048576.0
    });
    if let Some(legs) = report.product.get("person_legs").filter(|x| !x.is_null()) {
        row["person_legs"] = legs.clone();
    }
    Ok(row)
}

pub(super) fn report(mode: &str, paths: &[String]) -> Result<()> {
    let mut rows = Vec::new();
    for path in paths {
        let p = Path::new(path);
        let row = match mode {
            "--transit-table" => transit(p),
            "--access-adapter" => adapter::compare(p),
            _ => unreachable!(),
        }
        .map_err(|e| format!("{path}: {e}"))?;
        rows.push(row);
    }
    println!("{}", serde_json::to_string(&rows)?);
    Ok(())
}
