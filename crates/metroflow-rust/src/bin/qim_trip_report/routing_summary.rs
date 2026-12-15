//! Native remaining historical routing report. Parse only used fields;
//! visit queue observations row-major and preserve historical tie conventions.
use super::{od_access, routing_stats, Res};
use rayon::prelude::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs::File, io::BufReader, path::Path};

const RUNS: [&str; 15] = [
    "A", "Adyn", "B", "C", "C0", "D", "Dfixed", "A2fixed", "A2dyn", "D2fixed", "D2", "Ca30",
    "Da30", "D2a30", "Aa30",
];
const ENTRY: [(&str, usize); 11] = [
    ("c44", 44),
    ("c50", 50),
    ("c52", 52),
    ("c54", 54),
    ("added_link", 1586),
    ("c46", 46),
    ("c48", 48),
    ("bridge", 0),
    ("bridge_g34", 2),
    ("c42", 42),
    ("c1582", 1582),
];
const CLASSES: [&str; 3] = ["car", "freight", "bus"];
#[derive(Deserialize)]
struct WatchCell {
    hops: u64,
    distance_m: f64,
    storage_m: f64,
}
fn default_stride() -> usize {
    3
}
#[derive(Deserialize)]
struct Watch {
    cells: Vec<WatchCell>,
    #[serde(default = "default_stride")]
    per_cell: usize,
}
#[derive(Deserialize)]
struct Digest {
    #[serde(default)]
    stuck_census: Value,
}
#[derive(Deserialize)]
struct Day {
    model_identity: Value,
    run_spec: Value,
    step_s: Value,
    vehicles: Value,
    persons: Value,
    cargo_kg: Value,
    freight: Value,
    car_travel_time_s: Value,
    road_ledger_by_class: Vec<Vec<f64>>,
    watch: Option<Watch>,
    watch_series: Option<Vec<Vec<f64>>>,
    cell_entered_end: Option<Vec<f64>>,
    route_choice: Option<Value>,
    wall_s: Option<Value>,
    peak_rss_bytes: Option<Value>,
    timing_s: Value,
    state_digests: Vec<Digest>,
}
#[derive(Deserialize)]
struct Entries {
    cell_entered_end: Option<Vec<f64>>,
}
fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Res<T> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
fn req(b: bool, msg: &str) -> Res<()> {
    if b {
        Ok(())
    } else {
        Err(msg.into())
    }
}
fn finite(x: f64) -> Res<f64> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err("nonfinite report field".into())
    }
}
fn num(v: &Value) -> Res<f64> {
    finite(v.as_f64().ok_or("missing numeric field")?)
}
#[derive(Clone, Default)]
struct CellStats {
    blocked: Option<f64>,
    low: Option<f64>,
    peak: f64,
}
fn queue(w: Option<&Watch>, rows: Option<&[Vec<f64>]>) -> Res<Value> {
    let Some(w) = w else { return Ok(Value::Null) };
    let rows = rows.ok_or("missing watch series")?;
    req(
        !rows.is_empty() && !w.cells.is_empty() && w.per_cell >= 3,
        "invalid watch shape",
    )?;
    let width = 1usize
        .checked_add(
            w.cells
                .len()
                .checked_mul(w.per_cell)
                .ok_or("watch width overflow")?,
        )
        .ok_or("watch width overflow")?;
    let mut stats = vec![CellStats::default(); w.cells.len()];
    for (i, c) in w.cells.iter().enumerate() {
        req(
            c.storage_m.is_finite() && c.storage_m >= 0. && c.distance_m.is_finite(),
            "invalid watch cell",
        )?;
        stats[i].peak = f64::NEG_INFINITY;
    }
    for row in rows {
        req(row.len() >= width, "short watch row")?;
        let t = finite(row[0])?;
        for ((s, c), v) in stats
            .iter_mut()
            .zip(&w.cells)
            .zip(row[1..width].chunks_exact(w.per_cell))
        {
            let occ = finite(v[0])?;
            let held = occ + if w.per_cell >= 4 { finite(v[3])? } else { 0. };
            if s.blocked.is_none() && held >= c.storage_m - 12. - 1e-6 {
                s.blocked = Some(t);
            }
            // Legacy definition: earliest low occupancy strictly after 36000,
            // even if that sample precedes first blockage. Do not relabel as a
            // causal clearance time.
            if s.low.is_none() && t > 36000. && occ <= 0.2 * c.storage_m {
                s.low = Some(t);
            }
            s.peak = s.peak.max(finite(v[1])?);
        }
    }
    let mut count = 0usize;
    let mut recovered = 0usize;
    let mut onset: Option<f64> = None;
    let mut far: Option<(f64, f64)> = None;
    let mut last: Option<f64> = None;
    for (s, c) in stats.iter().zip(&w.cells) {
        if let Some(t) = s.blocked {
            if c.hops == 0 {
                continue;
            }
            count += 1;
            onset = Some(onset.map_or(t, |x| x.min(t)));
            let k = (c.distance_m, -t);
            if far.is_none_or(|v| k > v) {
                far = Some(k);
            }
            if t != 0. {
                if let Some(z) = s.low {
                    recovered += 1;
                    last = Some(last.map_or(z, |x| x.max(z)));
                }
            }
        }
    }
    Ok(
        json!({"bottleneck_peak_atoms":stats[0].peak,"cells_blocked_upstream":count,"onset_s":onset,
        "farthest_blocked_m":far.map_or(0.,|x|x.0),"recovered":[recovered,count],
        "recovery_last_after_36000_s":last.map(|x|x-36000.)}),
    )
}
fn delay(r: &Day) -> Res<(Value, f64)> {
    req(
        r.road_ledger_by_class.len() <= CLASSES.len(),
        "road classes",
    )?;
    let mut m = BTreeMap::new();
    let mut total = 0.;
    for (k, row) in r.road_ledger_by_class.iter().enumerate() {
        req(
            row.len() >= 4 && row[..4].iter().all(|x| x.is_finite() && *x >= 0.),
            "invalid road ledger",
        )?;
        let x = row[2] + row[3];
        total += x;
        m.insert(CLASSES[k],json!({"source_wait_veh_s":row[2],"stop_line_wait_veh_s":row[3],"per_vehicle_s":if row[0]!=0.{Some(x/row[0])}else{None}}));
    }
    Ok((json!(m), total))
}
fn top_diff(entries: &[f64], base: &[f64], k: usize, descending: bool) -> Res<Vec<(usize, f64)>> {
    let mut a = entries
        .iter()
        .zip(base)
        .enumerate()
        .map(|(i, (x, y))| Ok((i, finite(x - y)?)))
        .collect::<Res<Vec<_>>>()?;
    let cmp = |x: &(usize, f64), y: &(usize, f64)| {
        let c = x.1.partial_cmp(&y.1).unwrap().then(x.0.cmp(&y.0));
        if descending {
            c.reverse()
        } else {
            c
        }
    };
    if a.len() > k {
        a.select_nth_unstable_by(k, cmp);
        a.truncate(k);
    }
    a.sort_unstable_by(cmp);
    Ok(a)
}
fn summarize(dir: &Path, n: &str, base: Option<&[f64]>) -> Res<Value> {
    let r: Day = read(&dir.join(format!("{n}.json")))?;
    let (delay, total) = delay(&r)?;
    let a = r.persons["requested"].as_array().ok_or("person requests")?;
    let b = r.persons["completed"]
        .as_array()
        .ok_or("person completions")?;
    req(a.len() == b.len(), "person ledger shape")?;
    let unfinished = a
        .iter()
        .zip(b)
        .map(|(x, y)| Ok(num(x)? - num(y)?))
        .collect::<Res<Vec<_>>>()?;
    let mut s = json!({"identity":r.model_identity,"run_spec":r.run_spec,"step_s":r.step_s,"vehicles":r.vehicles,
        "persons":r.persons,"cargo_kg":r.cargo_kg,"freight":{"consignments":r.freight["consignments"],"consignments_delivered":r.freight["consignments_delivered"]},
        "unfinished":{"on_road":r.vehicles["on_road"],"pending_entry":r.vehicles["pending_entry"],"persons_not_completed":unfinished},
        "car_outward_s":r.car_travel_time_s["outward_release_to_completion"],"car_return_s":r.car_travel_time_s["return_release_to_completion"],
        "delay_by_class":delay,"delay_total_veh_s":total,"queue":queue(r.watch.as_ref(),r.watch_series.as_deref())?,
        "route_choice":r.route_choice,"wall_s":r.wall_s,"peak_rss_bytes":r.peak_rss_bytes,"simulation_s":r.timing_s["simulation"],
        "stuck_end":r.state_digests.last().ok_or("no state digest")?.stuck_census["physical_gridlock_cycles"]});
    if let Some(e) = r.cell_entered_end.as_ref() {
        s["entries"] = json!(ENTRY
            .into_iter()
            .map(|(k, i)| (k, e.get(i)))
            .collect::<BTreeMap<_, _>>());
        if let Some(b) = base {
            s["largest_entry_increase_vs_A"] = json!(top_diff(e, b, 10, true)?);
            s["largest_entry_decrease_vs_A"] = json!(top_diff(e, b, 5, false)?);
        }
    }
    // Release the parsed time series before CSV kernels to cap peak working set.
    drop(r);
    let p = dir.join(format!("{n}.trips.csv"));
    if p.is_file() {
        let tr = routing_stats::run_full(&p)?;
        for (k, v) in tr.as_object().ok_or("trip summary object")? {
            s[k] = v.clone();
        }
    }
    let p = dir.join(format!("{n}.od.csv"));
    if p.is_file() {
        s["od_costs"] = od_access::run(&p)?;
    }
    Ok(s)
}
fn compare_od(rows: &mut BTreeMap<String, Value>) -> Res<()> {
    let keys = ["B", "C", "D", "D2"];
    if keys
        .iter()
        .all(|k| rows.get(*k).is_some_and(|v| v["_od_means"].is_object()))
    {
        let mut records = Vec::new();
        let mut counts = [0usize; 5];
        for (k, v) in rows["B"]["_od_means"].as_object().unwrap() {
            let get = |n: &str| -> Option<f64> { rows.get(n)?["_od_means"].get(k)?[1].as_f64() };
            let (Some(b), Some(c), Some(d), Some(d2)) = (get("B"), get("C"), get("D"), get("D2"))
            else {
                continue;
            };
            let a = get("A");
            let n = v[0].as_u64().ok_or("OD count")?;
            counts[0] += usize::from(c < b);
            counts[1] += usize::from(d < c - 1e-9);
            counts[2] += usize::from(d > c + 1e-9);
            counts[3] += usize::from(d2 < c - 1e-9);
            counts[4] += usize::from(d2 > c + 1e-9);
            records.push((n, k.clone(), a, b, c, d, d2));
        }
        let n = records.len();
        let cmp = |a: &(u64, String, Option<f64>, f64, f64, f64, f64),
                   b: &(u64, String, Option<f64>, f64, f64, f64, f64)| {
            b.0.cmp(&a.0).then(b.1.cmp(&a.1))
        };
        if records.len() > 15 {
            records.select_nth_unstable_by(15, cmp);
            records.truncate(15);
        }
        records.sort_unstable_by(cmp);
        let top: Vec<_> = records
            .into_iter()
            .map(|(n, k, a, b, c, d, d2)| json!({"od":k,"n":n,"A":a,"B":b,"C":c,"D":d,"D2":d2}))
            .collect();
        rows.insert("od_compare_top".into(), json!(top));
        rows.insert("od_compare_counts".into(),json!({"ods":n,"C_better_than_B":counts[0],"D_better_than_C":counts[1],"D_worse_than_C":counts[2],"D2_better_than_C":counts[3],"D2_worse_than_C":counts[4]}));
    }
    for v in rows.values_mut() {
        if let Some(o) = v.as_object_mut() {
            o.remove("_od_means");
        }
    }
    Ok(())
}
pub fn run(dir: &Path) -> Res<Value> {
    let mut result = BTreeMap::new();
    for dt in [5, 10] {
        let p = dir.join(format!("A_dt{dt}.json"));
        let base = if p.is_file() {
            read::<Entries>(&p)?.cell_entered_end
        } else {
            None
        };
        let names: Vec<_> = RUNS
            .iter()
            .filter(|n| dir.join(format!("{n}_dt{dt}.json")).is_file())
            .collect();
        let pairs = names
            .par_iter()
            .map(|n| {
                Ok((
                    n.to_string(),
                    summarize(dir, &format!("{n}_dt{dt}"), base.as_deref())?,
                ))
            })
            .collect::<Res<Vec<_>>>()?;
        let mut rows: BTreeMap<_, _> = pairs.into_iter().collect();
        compare_od(&mut rows)?;
        result.insert(format!("dt{dt}"), json!(rows));
    }
    let mut cities = BTreeMap::new();
    for c in ["river", "coastal"] {
        for lab in ["fix", "dyn"] {
            let name = format!("{c}_{lab}_dt5");
            let p = dir.join(format!("{name}.json"));
            if !p.is_file() {
                continue;
            }
            let r: Day = read(&p)?;
            let (_, total) = delay(&r)?;
            cities.insert(name,json!({"car_outward_s":r.car_travel_time_s["outward_release_to_completion"],"vehicles":r.vehicles,
            "route_choice":r.route_choice,"wall_s":r.wall_s,"peak_rss_bytes":r.peak_rss_bytes,"simulation_s":r.timing_s["simulation"],"delay_total_veh_s":total}));
        }
    }
    if !cities.is_empty() {
        result.insert("cities".into(), json!(cities));
    }
    Ok(json!(result))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queue_legacy_recovery_and_peak() {
        let w = Watch {
            per_cell: 4,
            cells: vec![
                WatchCell {
                    hops: 0,
                    distance_m: 0.,
                    storage_m: 100.,
                },
                WatchCell {
                    hops: 1,
                    distance_m: 20.,
                    storage_m: 100.,
                },
            ],
        };
        let rows = vec![
            vec![36001., 2., 3., 0., 0., 0., 1., 0., 0.],
            vec![37000., 90., 7., 0., 0., 80., 5., 0., 9.],
        ];
        let q = queue(Some(&w), Some(&rows)).unwrap();
        assert_eq!(q["bottleneck_peak_atoms"], 7.);
        assert_eq!(q["onset_s"], 37000.);
        assert_eq!(q["recovery_last_after_36000_s"], 1.);
        assert_eq!(q["recovered"], json!([1, 1]));
    }
    #[test]
    fn top_ties() {
        let a = [2., 2., 1., 3.];
        let b = [1., 1., 1., 1.];
        assert_eq!(top_diff(&a, &b, 2, true).unwrap(), vec![(3, 2.), (1, 1.)]);
        assert_eq!(top_diff(&a, &b, 2, false).unwrap(), vec![(2, 0.), (0, 1.)]);
    }
    #[test]
    fn od_intersection_and_undefined() {
        let mut r = BTreeMap::new();
        for (k, x) in [("B", 4.), ("C", 3.), ("D", 2.), ("D2", 5.)] {
            r.insert(
                k.to_owned(),
                json!({"_od_means":{"1>2":[4,x],"2>3":[5,null]}}),
            );
        }
        compare_od(&mut r).unwrap();
        assert_eq!(
            r["od_compare_counts"],
            json!({"ods":1,"C_better_than_B":1,"D_better_than_C":1,"D_worse_than_C":0,"D2_better_than_C":0,"D2_worse_than_C":1})
        );
        assert!(r["od_compare_top"][0]["A"].is_null());
        assert!(r["B"].get("_od_means").is_none());
    }
}
