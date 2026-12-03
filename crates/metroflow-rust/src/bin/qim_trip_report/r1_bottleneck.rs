//! Historical R1 bottleneck report: selective parsing, row-major reduction.
//! Preserve the historical first-low-after-36000 diagnostic.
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
struct Cell {
    hops: u64,
    distance_m: f64,
    storage_m: f64,
}
fn stride_default() -> usize {
    3
}
#[derive(Deserialize)]
struct Watch {
    #[serde(default = "stride_default")]
    per_cell: usize,
    cells: Vec<Cell>,
}
#[derive(Deserialize)]
struct Baseline {
    road_ledger_by_class: Vec<Vec<f64>>,
    car_travel_time_s: Value,
}
#[derive(Deserialize)]
struct Day {
    watch: Watch,
    watch_series: Vec<Vec<f64>>,
    road_ledger_by_class: Vec<Vec<f64>>,
    car_travel_time_s: Value,
    vehicles: Value,
    max_atoms_on_road: Value,
    state_digests: Vec<Value>,
    wall_s: Option<Value>,
    model_identity: Value,
}
fn read<T: serde::de::DeserializeOwned>(p: &Path) -> Res<T> {
    Ok(serde_json::from_reader(BufReader::new(File::open(p)?))?)
}
fn finite(x: f64) -> Res<f64> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err("nonfinite bottleneck field".into())
    }
}
fn wait(x: &[Vec<f64>]) -> Res<f64> {
    let a = x.first().ok_or("car ledger missing")?;
    finite(*a.get(2).ok_or("car wait missing")? + *a.get(3).ok_or("car stop wait missing")?)
}
#[derive(Clone, Default)]
struct CellStat {
    blocked: Option<f64>,
    low: Option<f64>,
}
fn spillback(w: &Watch, rows: &[Vec<f64>]) -> Res<Value> {
    if w.per_cell < 3 || w.cells.is_empty() || rows.is_empty() {
        return Err("invalid watch shape".into());
    }
    let width = 1usize
        .checked_add(
            w.per_cell
                .checked_mul(w.cells.len())
                .ok_or("watch width overflow")?,
        )
        .ok_or("watch width overflow")?;
    let mut a = vec![CellStat::default(); w.cells.len()];
    for row in rows {
        if row.len() < width {
            return Err("short watch row".into());
        }
        let t = finite(row[0])?;
        for ((s, c), v) in a
            .iter_mut()
            .zip(&w.cells)
            .zip(row[1..width].chunks_exact(w.per_cell))
        {
            let occ = finite(v[0])?;
            let held = occ + if w.per_cell >= 4 { finite(v[3])? } else { 0. };
            if s.blocked.is_none() && held >= finite(c.storage_m)? - 12. - 1e-6 {
                s.blocked = Some(t);
            }
            if s.low.is_none() && t > 36000. && occ <= 0.2 * c.storage_m {
                s.low = Some(t);
            }
        }
    }
    let mut n = 0;
    let mut nrec = 0;
    let mut onset: Option<f64> = None;
    let mut far: Option<(f64, f64)> = None;
    let mut last: Option<f64> = None;
    for (s, c) in a.iter().zip(&w.cells) {
        if c.hops == 0 {
            continue;
        }
        if let Some(t) = s.blocked {
            n += 1;
            onset = Some(onset.map_or(t, |x| x.min(t)));
            let k = (finite(c.distance_m)?, -t);
            if far.is_none_or(|x| k > x) {
                far = Some(k);
            }
            // Legacy Python truth test excludes a blockage at t=0.
            if t != 0. {
                if let Some(z) = s.low {
                    nrec += 1;
                    last = Some(last.map_or(z, |x| x.max(z)));
                }
            }
        }
    }
    let speed = match (far, onset) {
        (Some((d, mt)), Some(t)) if -mt > t => Some(d / (-mt - t)),
        _ => None,
    };
    Ok(
        json!({"cells_blocked":n,"spillback_onset_s":onset,"farthest_blocked_distance_m":far.map_or(0.,|x|x.0),
        "farthest_blocked_s":far.map(|x|-x.1),"effective_spillback_speed_m_s":speed,
        "recovered_cells":[nrec,n],"recovery_last_s_after_removal":last.map(|x|x-36000.)}),
    )
}
fn summarize(d: Day, b: Option<Baseline>) -> Res<Value> {
    let mut s = spillback(&d.watch, &d.watch_series)?;
    let t = &d.car_travel_time_s["outward_release_to_completion"];
    let added = if let Some(b) = &b {
        Some(wait(&d.road_ledger_by_class)? - wait(&b.road_ledger_by_class)?)
    } else {
        None
    };
    let extra = json!({"completed":d.vehicles["completed"],"offered":d.vehicles["offered"],"left_on_road_24h":d.vehicles["on_road"],
        "pending_24h":d.vehicles["pending_entry"],"added_wait_veh_s":added,"outward_mean_s":t["mean"],
        "baseline_outward_mean_s":b.as_ref().map(|x|&x.car_travel_time_s["outward_release_to_completion"]["mean"]),
        "outward_p95_s":t["p95"],"outward_max_s":t["max"],"peak_on_road":d.max_atoms_on_road,
        "stuck_end":d.state_digests.last().ok_or("missing end digest")?["stuck_census"]["physical_gridlock_cycles"],
        "wall_s":d.wall_s,"identity":d.model_identity});
    s.as_object_mut()
        .ok_or("spillback report")?
        .extend(extra.as_object().ok_or("extra report")?.clone());
    Ok(s)
}
pub fn run(r1: &Path, t04: &Path, g4c: &Path) -> Res<Value> {
    let mut jobs = Vec::<(String, PathBuf, PathBuf)>::new();
    for v in ["thru10", "thru20"] {
        for dt in ["10", "5", "2.5", "1.25"] {
            for (lab, d, bd, suffix) in [
                ("v4", r1, r1, "kw"),
                ("v3", g4c, t04, "kw"),
                ("v3legacy_v4bin", r1, r1, "kwlegacy"),
            ] {
                let p = d.join(format!("valley_{v}_dt{dt}_{suffix}.json"));
                let b = bd.join(format!("valley_dt{dt}_{suffix}.json"));
                if p.is_file() {
                    jobs.push((format!("{v}_dt{dt}_{lab}"), p, b));
                }
            }
        }
    }
    let values = jobs
        .par_iter()
        .map(|(k, p, b)| -> Res<(String, Value)> {
            let d: Day = read(p)?;
            let baseline = if b.is_file() {
                Some(read::<Baseline>(b)?)
            } else {
                None
            };
            Ok((k.clone(), summarize(d, baseline)?))
        })
        .collect::<Res<Vec<_>>>()?;
    Ok(json!(values.into_iter().collect::<BTreeMap<_, _>>()))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_first_low_and_tie() {
        let w = Watch {
            per_cell: 4,
            cells: vec![
                Cell {
                    hops: 0,
                    distance_m: 0.,
                    storage_m: 100.,
                },
                Cell {
                    hops: 1,
                    distance_m: 100.,
                    storage_m: 100.,
                },
                Cell {
                    hops: 2,
                    distance_m: 200.,
                    storage_m: 100.,
                },
            ],
        };
        let r = vec![
            vec![36001., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.],
            vec![37000., 0., 0., 0., 0., 80., 0., 0., 9., 0., 0., 0., 0.],
            vec![37100., 0., 0., 0., 0., 90., 0., 0., 0., 89., 0., 0., 0.],
        ];
        let a = spillback(&w, &r).unwrap();
        assert_eq!(a["cells_blocked"], 2);
        assert_eq!(a["spillback_onset_s"], 37000.);
        assert_eq!(a["farthest_blocked_s"], 37100.);
        assert_eq!(a["effective_spillback_speed_m_s"], 2.);
        assert_eq!(a["recovered_cells"], json!([2, 2]));
        assert_eq!(a["recovery_last_s_after_removal"], 1.);
    }
}
