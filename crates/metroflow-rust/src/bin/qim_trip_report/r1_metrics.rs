//! Selective decoding and native aggregation of historical R1 day observables.
use super::Res;
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
struct Hour {
    hour: Value,
    sinks: f64,
}
#[derive(Deserialize)]
struct CellDigest {
    entered: Value,
}
#[derive(Deserialize)]
struct Digest {
    sha256: Value,
    time_s: Value,
    cells: Option<CellDigest>,
    stuck_census: Option<Value>,
}
#[derive(Deserialize)]
struct Day {
    replica_scale: Option<f64>,
    car_travel_time_s: Value,
    road_ledger_by_class: Vec<Vec<f64>>,
    hourly: Vec<Hour>,
    series_per_minute: Vec<Vec<f64>>,
    vehicles: Value,
    timing_s: Value,
    wall_s: Option<Value>,
    peak_rss_bytes: Option<Value>,
    state_digests: Vec<Digest>,
    model_identity: Value,
}
fn finite(x: f64) -> Res<f64> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err("nonfinite R1 metric".into())
    }
}
fn summarize(d: Day) -> Res<Value> {
    let m = d.replica_scale.filter(|&x| x != 0.).unwrap_or(1.);
    if !m.is_finite() || m <= 0. {
        return Err("invalid replica scale".into());
    }
    let led = d.road_ledger_by_class.first().ok_or("missing car ledger")?;
    if led.len() < 4 || led[0] <= 0. {
        return Err("invalid car ledger".into());
    }
    let mut acc = 0.;
    let mut cum = Vec::with_capacity(d.hourly.len());
    for h in &d.hourly {
        acc += finite(h.sinks)? / m;
        cum.push(json!([h.hour, acc]));
    }
    // One pass, no occupancy intermediate vector.
    let mut peak: Option<f64> = None;
    let mut total = 0.;
    let mut n = 0usize;
    for (i, row) in d.series_per_minute.iter().enumerate() {
        let x = finite(*row.get(1).ok_or("missing occupancy")?)? / m;
        peak = Some(peak.map_or(x, |p| p.max(x)));
        if (360..1320).contains(&i) {
            total += x;
            n += 1;
        }
    }
    let end = d.state_digests.last().ok_or("missing final digest")?;
    let cells = d.state_digests.iter().rev().find(|x| x.cells.is_some());
    let tt = &d.car_travel_time_s;
    let stuck = end.stuck_census.as_ref().unwrap_or(&Value::Null);
    Ok(
        json!({"out_mean":tt["outward_release_to_completion"]["mean"],"ret_mean":tt["return_release_to_completion"]["mean"],
        "road_mean":tt["road_offer_to_exit"]["mean"],"out_p95":tt["outward_release_to_completion"]["p95"],
        "source_wait_per_car_s":finite(led[2]/led[0])?,"stop_line_wait_per_car_s":finite(led[3]/led[0])?,
        "peak_on_road":peak,"mean_on_road_06_22":total/n.max(1) as f64,
        "completed":d.vehicles["completed"],"offered":d.vehicles["offered"],"left_on_road":d.vehicles["on_road"],"pending_end":d.vehicles["pending_entry"],
        "cum_hourly":cum,"entered_noon":cells.and_then(|x|x.cells.as_ref().map(|c|&c.entered)),"entered_noon_t":cells.map(|x|&x.time_s),
        "sim_s":d.timing_s["simulation"],"wall_s":d.wall_s,"peak_rss_bytes":d.peak_rss_bytes,"end_sha":end.sha256,"identity":d.model_identity,
        "stuck_end":{"heads_waiting_physical":stuck["heads_waiting_physical"],"heads_waiting_reservation":stuck["heads_waiting_reservation"],"physical_gridlock_cycles":stuck["physical_gridlock_cycles"]}}),
    )
}
fn run_one(p: &Path) -> Res<Value> {
    summarize(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
pub fn run(paths: &[PathBuf]) -> Res<Value> {
    let rows = paths
        .par_iter()
        .map(|p| {
            let key = p.to_str().ok_or("invalid path UTF8")?.to_owned();
            Ok((key, run_one(p)?))
        })
        .collect::<Res<Vec<_>>>()?;
    let n = rows.len();
    let out: BTreeMap<_, _> = rows.into_iter().collect();
    if out.len() != n {
        return Err("duplicate R1 metric file".into());
    }
    Ok(json!(out))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sliced_occupancy_and_last_cell_digest() {
        let mut series = vec![vec![0., 2.]; 1321];
        series[0][1] = 20.;
        series[360][1] = 4.;
        series[1320][1] = 40.;
        let d:Day=serde_json::from_value(json!({"replica_scale":2,"car_travel_time_s":{},
            "road_ledger_by_class":[[2.,2.,4.,6.]],"hourly":[{"hour":0,"sinks":2.},{"hour":1,"sinks":4.}],
            "series_per_minute":series,"vehicles":{},"timing_s":{},"state_digests":[{"sha256":"a","time_s":1,"cells":{"entered":[1]}},{"sha256":"b","time_s":2}],"model_identity":"x"})).unwrap();
        let x = summarize(d).unwrap();
        assert_eq!(x["peak_on_road"], 20.);
        assert_eq!(x["mean_on_road_06_22"], 961. / 960.);
        assert_eq!(x["cum_hourly"], json!([[0, 1.], [1, 3.]]));
        assert_eq!(x["entered_noon"], json!([1]));
        assert_eq!(x["end_sha"], "b");
    }
}
