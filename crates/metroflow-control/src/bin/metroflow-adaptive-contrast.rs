// Read only completed A11 cells, with no solver dependency or rerun.
use metroflow_control::{file_sha, read_json, require, Result};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader},
    path::Path,
};

const H: f64 = 86400.;
#[derive(Clone)]
struct Trip {
    id: u64,
    leg: i64,
    tag: u64,
    first: u64,
    last: u64,
    release: f64,
    offer: f64,
    exit: f64,
    complete: f64,
    depart: u64,
    enroute: u64,
}
struct Frame {
    time: f64,
    row: Vec<[u64; 4]>,
}
struct Run {
    out: Vec<Trip>,
    frames: Vec<Frame>,
    link_hash: String,
    link_ids: Vec<String>,
    summary: Value,
}
fn stats(mut x: Vec<f64>) -> Value {
    if x.is_empty() {
        return json!({"n":0});
    }
    x.sort_by(f64::total_cmp);
    let q = |p: f64| x[(p * (x.len() - 1) as f64).round() as usize];
    json!({"n":x.len(),"mean":x.iter().sum::<f64>()/x.len() as f64,"p50":q(0.5),"p95":q(0.95),"max":q(1.),"min":q(0.)})
}
fn is_due(t: f64) -> bool {
    t.is_finite() && t >= 0. && t <= H
}
fn bounded_end(t: f64) -> f64 {
    if is_due(t) {
        t
    } else {
        H
    }
}
fn durations(trips: &[Trip]) -> Value {
    let mut road = vec![];
    let mut horizon_road = vec![];
    let mut end_to_end = vec![];
    let mut horizon_release = vec![];
    for t in trips {
        if is_due(t.offer) {
            horizon_road.push(bounded_end(t.exit) - t.offer);
            if is_due(t.exit) {
                road.push(t.exit - t.offer)
            }
        }
        if is_due(t.release) {
            horizon_release.push(bounded_end(t.complete) - t.release);
            if is_due(t.complete) {
                end_to_end.push(t.complete - t.release)
            }
        }
    }
    json!({"created":trips.len(),"offered_at_horizon":horizon_road.len(),"road_exit_by_horizon":road.len(),"released_at_horizon":horizon_release.len(),
 "completed_by_horizon":end_to_end.len(),"road_observed_s":stats(road),"created_released_to_completion_observed_s":stats(end_to_end),
 "all_offered_road_duration_accrued_by_horizon_s":stats(horizon_road),"all_released_duration_accrued_by_horizon_s":stats(horizon_release)})
}
fn frame_data(path: &Path) -> Result<(String, Vec<Frame>)> {
    let mut frames = vec![];
    let mut rows: Vec<[u64; 4]> = vec![];
    let mut hash = String::new();
    let mut ended = false;
    let parse_row = |v: &Value| -> Result<[u64; 4]> {
        serde_json::from_value(v.clone()).map_err(|e| e.to_string())
    };
    for line in BufReader::new(File::open(path).map_err(|e| e.to_string())?).lines() {
        let v: Value =
            serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        match v["kind"].as_str() {
            Some("header") => {
                require(hash.is_empty(), "duplicate stream header")?;
                hash = v["link_ids_sha256"].as_str().ok_or("link hash")?.into();
                rows.resize(
                    v["link_count"].as_u64().ok_or("link count")? as usize,
                    [0; 4],
                );
            }
            Some("frame") => {
                let raw = v["rows"].as_array().ok_or("frame rows")?;
                match v["encoding"].as_str() {
                    Some("dense") => {
                        require(raw.len() == rows.len(), "dense width")?;
                        for (x, r) in rows.iter_mut().zip(raw) {
                            *x = parse_row(r)?;
                        }
                    }
                    Some("delta") => {
                        require(!frames.is_empty(), "first delta")?;
                        for pair in raw {
                            let i = pair[0].as_u64().ok_or("bad index")? as usize;
                            *rows.get_mut(i).ok_or("link index")? = parse_row(&pair[1])?;
                        }
                    }
                    _ => return Err("encoding".into()),
                }
                let time = v["time_s"].as_f64().ok_or("frame clock")?;
                require(time == 1800. * (frames.len() + 1) as f64, "frame time")?;
                frames.push(Frame {
                    time,
                    row: rows.clone(),
                });
            }
            Some("end") => ended = true,
            _ => return Err("unexpected stream record".into()),
        }
    }
    require(ended && frames.len() == 48, "incomplete stream")?;
    Ok((hash, frames))
}
fn load(dir: &Path) -> Result<Run> {
    let day = read_json(&dir.join("day.json"))?;
    let verify = read_json(&dir.join("verified.json"))?;
    require(
        verify["pass_scoped"] == true
            && day["time_s"] == H
            && verify["day_sha256"] == file_sha(&dir.join("day.json"))?,
        "unverified full day",
    )?;
    let n = day["integerization"]["car_vehicles_integer"]
        .as_u64()
        .ok_or("outward count")? as usize;
    let mut cars = vec![];
    let mut n_all = 0;
    let mut lines =
        BufReader::new(File::open(dir.join("trips.csv")).map_err(|e| e.to_string())?).lines();
    let header = lines
        .next()
        .ok_or("missing csv header")?
        .map_err(|e| e.to_string())?;
    require(header=="id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered","unexpected CSV columns")?;
    for l in lines {
        let line = l.map_err(|e| e.to_string())?;
        let v: Vec<_> = line.split(',').collect();
        require(v.len() == 18, "trip row width")?;
        let u = |i: usize| v[i].parse::<u64>().map_err(|e| e.to_string());
        let f = |i: usize| v[i].parse::<f64>().map_err(|e| e.to_string());
        require(u(0)? == n_all, "discontinuous trip ID")?;
        n_all += 1;
        if u(1)? != 0 {
            continue;
        }
        cars.push(Trip {
            id: u(0)?,
            leg: v[2].parse::<i64>().map_err(|e| e.to_string())?,
            tag: u(3)?,
            first: u(5)?,
            last: u(6)?,
            release: f(9)?,
            offer: f(10)?,
            exit: f(11)?,
            complete: f(12)?,
            depart: u(7)?,
            enroute: u(8)?,
        });
    }
    require(
        n_all
            == day["vehicles"]["trips_created"]
                .as_u64()
                .ok_or("vehicle count")?
            && cars.len() >= n,
        "trip coverage",
    )?;
    require(
        cars[..n].iter().enumerate().all(|(i, t)| t.id == i as u64),
        "outward population not the canonical prefix",
    )?;
    let (hash, frames) = frame_data(&dir.join("stdout"))?;
    let launch = read_json(&dir.join("launch.json"))?;
    let bound = launch["inputs"]
        .as_object()
        .ok_or("bound inputs")?
        .iter()
        .find(|(path, _)| {
            Path::new(path)
                .file_name()
                .is_some_and(|n| n == "manifest.json")
        })
        .ok_or("manifest binding")?;
    let path = Path::new(bound.0);
    require(file_sha(path)? == *bound.1, "manifest changed since launch")?;
    let manifest = read_json(path)?;
    let link_ids: Vec<String> = serde_json::from_value(manifest["static"]["link_ids"].clone())
        .map_err(|e| e.to_string())?;
    require(link_ids.len() == frames[0].row.len(), "link registry width")?;
    let summary = json!({"binary_sha256":day["executable_sha256"],"trips_csv_sha256":file_sha(&dir.join("trips.csv"))?,
 "day_sha256":verify["day_sha256"],"topology_link_registry_sha256":hash,"persons":day["persons"],"vehicles":day["vehicles"],"route_counts":day["route_choice"]["counters"],
 "all_car":durations(&cars),"outward_car":durations(&cars[..n]),"return_car":durations(&cars[n..])});
    cars.truncate(n);
    Ok(Run {
        out: cars,
        frames,
        link_hash: hash,
        link_ids,
        summary,
    })
}
fn compare(a: &Run, b: &Run) -> Result<Value> {
    require(
        a.link_hash == b.link_hash
            && a.out.len() == b.out.len()
            && a.summary["binary_sha256"] == b.summary["binary_sha256"],
        "topology or outward count mismatch",
    )?;
    let mut delta = vec![];
    let mut restricted = vec![];
    let mut abs = vec![];
    let mut changed = [0; 2];
    let mut exit_status = [0_u64; 4];
    let mut signed_counts = [0_u64; 3];
    let mut signed_one_second = [0_u64; 3];
    for (u, v) in a.out.iter().zip(&b.out) {
        require(
            (u.id, u.leg, u.tag, u.first, u.last, u.release.to_bits())
                == (v.id, v.leg, v.tag, v.first, v.last, v.release.to_bits()),
            "outward preparation differs",
        )?;
        exit_status[(is_due(u.exit) as usize) + 2 * (is_due(v.exit) as usize)] += 1;
        if is_due(u.offer) && is_due(v.offer) && is_due(u.exit) && is_due(v.exit) {
            let d = (v.exit - v.offer) - (u.exit - u.offer);
            signed_counts[if d < 0. {
                0
            } else if d > 0. {
                2
            } else {
                1
            }] += 1;
            signed_one_second[if d < -1. {
                0
            } else if d > 1. {
                2
            } else {
                1
            }] += 1;
            delta.push(d);
            abs.push(d.abs());
        }
        if is_due(u.release) {
            restricted.push(bounded_end(v.complete) - bounded_end(u.complete));
        }
        changed[0] += (u.depart != v.depart) as u64;
        changed[1] += (u.enroute != v.enroute) as u64;
    }
    let mut endpoint_l1 = [0_u64; 4];
    let mut maximum_frame_l1 = [0_u64; 4];
    let mut bin_flow_l1 = [0_u64; 2];
    let mut largest_bin_link = [0_u64; 2];
    let mut occupancy_samples_l1 = 0u64;
    for (j, (u, v)) in a.frames.iter().zip(&b.frames).enumerate() {
        require(
            u.time == v.time && u.row.len() == v.row.len(),
            "frame registry",
        )?;
        endpoint_l1 = [0; 4];
        for i in 0..u.row.len() {
            for k in 0..4 {
                endpoint_l1[k] += u.row[i][k].abs_diff(v.row[i][k]);
            }
            for k in 2..4 {
                let up = if j == 0 { 0 } else { a.frames[j - 1].row[i][k] };
                let vp = if j == 0 { 0 } else { b.frames[j - 1].row[i][k] };
                let d = (u.row[i][k] - up).abs_diff(v.row[i][k] - vp);
                bin_flow_l1[k - 2] += d;
                largest_bin_link[k - 2] = largest_bin_link[k - 2].max(d);
            }
        }
        for k in 0..4 {
            maximum_frame_l1[k] = maximum_frame_l1[k].max(endpoint_l1[k]);
        }
        occupancy_samples_l1 += endpoint_l1[0];
    }
    require(a.link_ids == b.link_ids, "physical link IDs differ")?;
    let last_a = &a.frames.last().unwrap().row;
    let last_b = &b.frames.last().unwrap().row;
    let tops: Vec<_> = (0..4)
        .map(|k| {
            let mut ids: Vec<_> = (0..a.link_ids.len()).collect();
            ids.sort_by_key(|&i| std::cmp::Reverse(last_b[i][k].abs_diff(last_a[i][k])));
            ids.into_iter()
                .take(5)
                .filter(|&i| last_a[i][k] != last_b[i][k])
                .map(|i| json!({"cell":i,"link":a.link_ids[i],"A":last_a[i][k],"B":last_b[i][k]}))
                .collect::<Vec<_>>()
        })
        .collect();
    Ok(
        json!({"outward_exit_neither_A_only_B_only_both":exit_status,"top_final_link_differences_by_column":tops,"outward_matched":a.out.len(),"outward_both_exited":delta.len(),"outward_road_delta_s":stats(delta),"outward_abs_road_delta_s":stats(abs),
 "outward_faster_equal_slower_counts":signed_counts,"outward_faster_within_slower_one_second_counts":signed_one_second,"outward_release_to_horizon_completion_delta_s":stats(restricted),"outward_departure_switch_flag_changed":changed[0],"outward_enroute_switch_count_changed":changed[1],
 "all_car_delta_b_minus_a": (["mean","p95","max"].into_iter().map(|k|(k,b.summary["all_car"]["road_observed_s"][k].as_f64().zip(a.summary["all_car"]["road_observed_s"][k].as_f64()).map(|(v,u)|v-u))).collect::<BTreeMap<_,_>>()),
 "end_link_l1_occupied_pending_cumulative_in_out":endpoint_l1,"max_frame_link_l1_occupied_pending_cumulative_in_out":maximum_frame_l1,
 "sum_sampled_occupied_link_l1":occupancy_samples_l1,"sum_link_and_bin_l1_entry_exit_counts":bin_flow_l1,"max_one_link_one_bin_abs_entry_exit_difference":largest_bin_link}),
    )
}
fn main() -> Result<()> {
    let args = std::env::args().collect::<Vec<_>>();
    require(args.len() == 3, "usage: contrast CITY_DIR OUTPUT")?;
    let dir = Path::new(&args[1]);
    let mut cells = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    for h in ["H0", "H1"] {
        let mut loaded = BTreeMap::new();
        for (arm, dt) in [
            ("B2", "5"),
            ("B2", "2p5"),
            ("B2", "1p25"),
            ("B0", "5"),
            ("B1", "5"),
            ("B3", "5"),
        ] {
            let key = format!("{arm}_{dt}");
            let id = format!("A11_M_{h}_{arm}_PS7_DT{dt}");
            let path = dir.join(&id);
            if !path.join("verified.json").is_file() {
                cells.insert(id, json!({"status":"no verified day"}));
                continue;
            }
            let r = load(&path)?;
            cells.insert(id, r.summary.clone());
            loaded.insert(key, r);
        }
        for (a, b) in [
            ("B2_5", "B2_2p5"),
            ("B2_2p5", "B2_1p25"),
            ("B2_5", "B2_1p25"),
            ("B0_5", "B2_5"),
            ("B1_5", "B2_5"),
            ("B3_5", "B2_5"),
        ] {
            if let (Some(x), Some(y)) = (loaded.get(a), loaded.get(b)) {
                pairs.insert(format!("{h}_{a}_to_{b}"), compare(x, y)?);
            }
        }
    }
    let val = json!({"cells":cells,"contrasts":pairs,"units":"seconds per trip; link and bin differences in integer vehicle atoms, 1800-second bins",
 "method":"Positive differences are B minus A. Nearest rounded index p*(n-1), as in the native producer. Accrued durations are restricted to the simulated day. Future scheduled completions are censored. Outward cars are allocated before the run in identical calendar order; exact (id,leg,orig_tag,origin,destination,release bits) checked within each topology. Endogenous return serial IDs are not paired. All-car and return-arm means/p95/max are marginal distributions."});
    serde_json::to_writer_pretty(File::create_new(&args[2]).map_err(|e| e.to_string())?, &val)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_scheduled_future_completion_is_right_censored() {
        let mut t = Trip {
            id: 0,
            leg: 0,
            tag: 0,
            first: 0,
            last: 0,
            release: H - 60.,
            offer: H - 30.,
            exit: H - 10.,
            complete: H + 20.,
            depart: 0,
            enroute: 0,
        };
        let a = durations(std::slice::from_ref(&t));
        assert_eq!(a["completed_by_horizon"], 0);
        assert_eq!(a["road_observed_s"]["mean"], 20.);
        assert_eq!(a["all_released_duration_accrued_by_horizon_s"]["mean"], 60.);
        t.offer = f64::NAN;
        t.exit = f64::NAN;
        let b = durations(&[t]);
        assert_eq!(b["offered_at_horizon"], 0);
        assert_eq!(b["released_at_horizon"], 1);
    }
}
