#[path = "qim_trip_report/invariants.rs"]
mod invariants;
#[path = "qim_trip_report/g5_reference.rs"]
mod g5_reference;
#[path = "qim_trip_report/access_summary.rs"]
mod access_summary;
#[path = "qim_trip_report/checkpointability.rs"]
mod checkpointability;
#[path = "qim_trip_report/phase_summary.rs"]
mod phase_summary;
#[path = "qim_trip_report/budget_summary.rs"]
mod budget_summary;
#[path = "qim_trip_report/forward_score.rs"]
mod forward_score;
#[path = "qim_trip_report/r1_summary.rs"]
mod r1_summary;
#[path = "qim_trip_report/r1_bottleneck.rs"]
mod r1_bottleneck;
#[path = "qim_trip_report/r1_metrics.rs"]
mod r1_metrics;
#[path = "qim_trip_report/routing_summary.rs"]
mod routing_summary;
#[path = "qim_trip_report/od_access.rs"]
mod od_access;
#[path = "qim_trip_report/od.rs"]
mod od;
#[path = "qim_trip_report/routing_stats.rs"]
mod routing_stats;
use rayon::prelude::*;
use serde_json::{json, Value as V};
use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;
const CRITERIA: &str = "T04: mean |m(dt) - m(dt/2)| <= max(1 s, 2 % of m(dt/2)); completion curve max hourly |C(dt)-C(dt/2)| <= 2 % of total demand";

fn field<'a>(v: &'a V, path: &str) -> Res<&'a V> {
    v.pointer(path)
        .ok_or_else(|| format!("missing {path}").into())
}

fn number(v: &V) -> Res<f64> {
    v.as_f64().ok_or_else(|| "expected numeric field".into())
}

fn time_field<'a>(txt: &'a str, label: &str) -> Res<&'a str> {
    txt.lines()
        .find(|s| s.contains(label))
        .and_then(|s| s.split_whitespace().last())
        .ok_or_else(|| format!("missing time statistic {label}").into())
}

fn read_run(d: &Path, n: &str) -> Res<(V, String)> {
    Ok((
        serde_json::from_slice(&fs::read(d.join(format!("{n}.json")))?)?,
        fs::read_to_string(d.join(format!("{n}.time")))?,
    ))
}

// Reuse the CSV record buffer, decoding only the columns used by each observer.
fn visit_csv<const N: usize>(
    p: &Path,
    keys: [&str; N],
    mut visit: impl FnMut([&str; N]) -> Res<()>,
) -> Res<()> {
    let mut rdr = csv::Reader::from_path(p)?;
    let headers = rdr.headers()?;
    let mut idx = [0; N];
    for (slot, k) in idx.iter_mut().zip(keys) {
        *slot = headers
            .iter()
            .position(|x| x == k)
            .ok_or_else(|| format!("missing column {k} in {}", p.display()))?;
    }
    let mut row = csv::StringRecord::new();
    while rdr.read_record(&mut row)? {
        visit(idx.map(|i| &row[i]))?;
    }
    Ok(())
}

fn l1_trips(p: &Path) -> Res<V> {
    let (mut rows, mut entered, mut early, mut after) = (0u64, 0u64, 0u64, 0u64);
    let mut lead = 0.0_f64;
    visit_csv(
        p,
        ["mode", "entered", "offered", "release"],
        |[m, e, o, r]| {
            if m == "0" {
                let (e, o, r) = (e.parse::<f64>()?, o.parse::<f64>()?, r.parse::<f64>()?);
                rows += 1;
                if !e.is_nan() {
                    entered += 1;
                    if e < o - 1e-9 {
                        early += 1;
                        lead = lead.max(o - e);
                    }
                }
                after += u64::from(r > o + 1e-9);
            }
            Ok(())
        },
    )?;
    Ok(
        json!({"car_rows":rows,"with_entry":entered,"entered_before_offer":early as f64,"max_lead_s":lead,"release_after_offer":after}),
    )
}

struct Day {
    summary: V,
    curve: Vec<f64>,
    horizon: f64,
    trips: Option<V>,
}
fn l1_day(d: &Path, n: &str) -> Res<Day> {
    let (r, time) = read_run(d, n)?;
    let tt = field(&r, "/car_travel_time_s")?;
    let digests = field(&r, "/state_digests")?
        .as_array()
        .and_then(|a| a.last())
        .ok_or("missing end digest")?;
    let mut summary = json!({"identity":field(&r,"/model_identity")?,"out_mean":field(tt,"/outward_release_to_completion/mean")?,"ret_mean":field(tt,"/return_release_to_completion/mean")?,"road_mean":field(tt,"/road_offer_to_exit/mean")?,"out_p95":field(tt,"/outward_release_to_completion/p95")?,"completed":field(&r,"/vehicles/completed")?,"offered":field(&r,"/vehicles/offered")?,"audit":field(&r,"/offer_entry_audit")?,"end_sha":field(digests,"/sha256")?,"wall":time_field(&time,"Elapsed")?,"rss_kib":time_field(&time,"Maximum resident")?.parse::<u64>()?});
    if let Some(v) = r.pointer("/product/person_legs") {
        summary["person_legs"] = v.clone();
    }
    for (k, path, out) in [
        ("persons", "/persons", "persons"),
        (
            "multimodal_realized",
            "/multimodal_realized/outward_by_mode",
            "outward_by_mode",
        ),
    ] {
        if r[k].as_object().is_some_and(|obj| !obj.is_empty()) {
            summary[out] = field(&r, path)?.clone();
        }
    }
    let mut acc = 0.0;
    let horizon = number(field(&r, "/time_s")?)?;
    let hourly = field(&r, "/hourly")?.as_array().ok_or("invalid hourly")?;
    if horizon <= 0.0 || hourly.len() as f64 != (horizon / 3600.0).ceil() {
        return Err(format!("{n}: incomplete hourly grid for horizon {horizon}").into());
    }
    let mut curve = Vec::with_capacity(hourly.len());
    for (i, h) in hourly.iter().enumerate() {
        if field(h, "/hour")?.as_u64() != Some(i as u64) {
            return Err(format!("{n}: missing or unordered hour {i}").into());
        }
        acc += number(field(h, "/sinks")?)?;
        curve.push(acc);
    }
    let p = d.join(format!("{n}.trips.csv"));
    Ok(Day {
        summary,
        horizon,
        curve,
        trips: if p.exists() {
            Some(l1_trips(&p)?)
        } else {
            None
        },
    })
}

fn l1(d: &Path, names: &[String]) -> Res<V> {
    let days: BTreeMap<_, _> = names
        .par_iter()
        .map(|n| Ok((n.clone(), l1_day(d, n)?)))
        .collect::<Res<_>>()?;
    let mut out = json!({"criteria":CRITERIA,"runs":{},"trip_tables":{},"t04":{}});
    for (n, day) in &days {
        out["runs"][n] = day.summary.clone();
        if let Some(t) = &day.trips {
            out["trip_tables"][n] = t.clone();
        }
    }
    for prefix in ["car_birth", "car_offer", "mm_birth", "mm_offer"] {
        let [Some(a), Some(b), Some(c)] =
            ["10", "5", "2.5"].map(|dt| days.get(&format!("{prefix}_dt{dt}")))
        else {
            continue;
        };
        if a.horizon != b.horizon || b.horizon != c.horizon {
            return Err(format!("{prefix}: mismatched T04 horizons").into());
        }
        let total = c.summary["offered"]
            .as_array()
            .ok_or("invalid offered")?
            .iter()
            .map(number)
            .sum::<Res<f64>>()?;
        if total <= 0.0 {
            return Err("zero offered demand for T04".into());
        }
        for (key, x, y) in [("10_vs_5", a, b), ("5_vs_2.5", b, c)] {
            let mut row = json!({});
            for m in ["out_mean", "ret_mean", "road_mean"] {
                let (s, t) = (number(&x.summary[m])?, number(&y.summary[m])?);
                let err = (s - t).abs();
                let tol = (0.02 * t).max(1.0);
                row[m] = json!({"dt":s,"ref":t,"err":err,"tol":tol,"pass":err<=tol});
            }
            let ce = x
                .curve
                .iter()
                .zip(&y.curve)
                .map(|(u, v)| (u - v).abs())
                .fold(0.0, f64::max)
                / total;
            row["completion_curve"] = json!({"err_share":ce,"tol":0.02,"pass":ce<=0.02});
            out["t04"][prefix][key] = row;
        }
    }
    Ok(out)
}

// CPython 3.12 sum uses compensated summation on the sorted wait series.
fn wait_sum(ws: &[f64]) -> f64 {
    let (mut s, mut c) = (0.0_f64, 0.0_f64);
    for &w in ws {
        let t = s + w;
        c += if s.abs() >= w.abs() {
            (s - t) + w
        } else {
            (w - t) + s
        };
        s = t;
    }
    s + c
}
fn one_decimal(v: f64) -> Res<f64> {
    Ok(format!("{v:.1}").parse()?)
}

fn l3_day(d: &Path, n: &str) -> Res<V> {
    let (r, time) = read_run(d, n)?;
    let mut waits = BTreeMap::<String, Vec<f64>>::new();
    let mut cells = HashMap::<String, (u64, f64, f64)>::new();
    visit_csv(
        &d.join(format!("{n}.trips.csv")),
        ["mode", "entered", "offered", "first_cell"],
        |[m, e, o, c]| {
            let w = e.parse::<f64>()? - o.parse::<f64>()?;
            if w.is_nan() {
                return Ok(());
            }
            if !w.is_finite() {
                return Err("nonfinite wait".into());
            }
            if !waits.contains_key(m) {
                waits.insert(m.to_owned(), Vec::new());
            }
            waits.get_mut(m).unwrap().push(w);
            if m == "0" {
                if !cells.contains_key(c) {
                    cells.insert(c.to_owned(), (0, 0.0, 0.0));
                }
                let cell = cells.get_mut(c).unwrap();
                cell.0 += 1;
                cell.1 += w;
                cell.2 = cell.2.max(w);
            }
            Ok(())
        },
    )?;
    let mut out = json!({});
    for (m, mut ws) in waits {
        ws.sort_unstable_by(f64::total_cmp);
        let n = ws.len();
        let k = match m.as_str() {
            "0" => "car",
            "1" => "freight",
            "2" => "bus_leg",
            s => s,
        };
        out[k] = json!({"n":n,"mean_s":wait_sum(&ws)/n as f64,"max_s":ws[n-1],"p95_s":ws[(0.95*(n-1) as f64).round_ties_even() as usize],"over_600_s":n-ws.partition_point(|v|*v<=600.0)});
    }
    let mut ranked: Vec<_> = cells
        .into_iter()
        .map(|(k, (n, s, m))| (s / n as f64, k, n, m))
        .collect();
    ranked.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    let worst = ranked
        .iter()
        .take(5)
        .map(|(m, k, n, x)| Ok(json!([k, one_decimal(*m)?, n, one_decimal(*x)?])))
        .collect::<Res<Vec<_>>>()?;
    out["car_origin_cells"] = json!({"cells":ranked.len(),"cells_mean_over_60_s":ranked.iter().filter(|a|a.0>60.0).count(),"worst5":worst});
    let identity = field(&r, "/model_identity")?
        .as_str()
        .ok_or("invalid identity")?;
    let tail = &identity[identity.char_indices().rev().nth(79).map_or(0, |(i, _)| i)..];
    out["outcomes"] = json!({"transit_completed":field(&r,"/multimodal/by_mode/transit/completed")?,"transit_d2d_mean_s":r.pointer("/multimodal/by_mode/transit/door_to_door_s/mean"),"car_outward_mean_s":field(&r,"/car_travel_time_s/outward_release_to_completion/mean")?,"car_road_mean_s":field(&r,"/car_travel_time_s/road_offer_to_exit/mean")?,"person_legs_completed":r.pointer("/product/person_legs/completed"),"identity_tail":tail});
    out["wall"] = json!(time_field(&time, "Elapsed")?);
    Ok(out)
}

fn main() -> Res<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().and_then(|v| v.to_str()) == Some("invariants") {
        match invariants::cli(&args[1..]) {
            Ok(true) => return Ok(()),
            Ok(false) => std::process::exit(1),
            Err(e) => { eprintln!("QIM invariant audit: {e}"); std::process::exit(2); }
        }
    }
    if args.first().and_then(|v| v.to_str()) == Some("g5-reference") {
        let result = (|| -> Res<bool> {
            if args.len() != 2 && args.len() != 3 {
                return Err("usage: metroflow-qim-trip-report g5-reference INPUT [OUTPUT]".into());
            }
            let report = g5_reference::run(Path::new(&args[1]))?;
            let checks = report["results"].as_object().ok_or("G5 report missing results")?;
            let pass = checks.values().try_fold(true, |acc, v| {
                v.as_bool().map(|b| acc && b).ok_or("G5 non-Boolean result")
            })?;
            use std::io::Write;
            if args.len() == 3 {
                let mut output = std::fs::File::create_new(&args[2])?;
                serde_json::to_writer_pretty(&mut output, &report)?;
                output.write_all(b"\n")?;
                output.flush()?;
            }
            println!("{}", serde_json::to_string(&report["results"])?);
            std::io::stdout().flush()?;
            Ok(pass)
        })();
        match result {
            Ok(true) => return Ok(()),
            Ok(false) => std::process::exit(1),
            Err(e) => { eprintln!("G5 reference: {e}"); std::process::exit(2); }
        }
    }
    if args.first().and_then(|v|v.to_str())==Some("access-summary") {
        if args.len()!=3{return Err("usage: metroflow-qim-trip-report access-summary DIR OUTPUT".into());}
        let dir=Path::new(&args[1]);
        let out=access_summary::run(&dir.join("access/input_summary.json"),dir,true)?;
        let text=serde_json::to_string_pretty(&out)?+"\n";
        use std::io::Write;
        std::fs::File::create_new(&args[2])?.write_all(text.as_bytes())?;
        print!("{}",text);
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("access-summary-archived") {
        if args.len()!=4{return Err("usage: metroflow-qim-trip-report access-summary-archived META DIR OUTPUT".into());}
        let out=access_summary::run(Path::new(&args[1]),Path::new(&args[2]),false)?;
        let text=serde_json::to_string_pretty(&out)?+"\n";
        use std::io::Write;
        std::fs::File::create_new(&args[3])?.write_all(text.as_bytes())?;
        print!("{}",text);
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("checkpointability") {
        if args.len()!=2{return Err("usage: metroflow-qim-trip-report checkpointability JSONL".into());}
        let out=checkpointability::run(Path::new(&args[1]))?;
        println!("{}",serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("phase-summary") {
        let paths:Vec<_>=args[1..].iter().map(PathBuf::from).collect();
        let out=phase_summary::run(&paths)?;
        println!("{}",serde_json::to_string_pretty(&out)?);
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("budget-summary") {
        if args.len()!=6{return Err("usage: metroflow-qim-trip-report budget-summary CONTROL CONTROL_MONITOR WIDE WIDE_MONITOR OUTPUT_JSON".into());}
        let out=budget_summary::run(Path::new(&args[1]),Path::new(&args[2]),Path::new(&args[3]),Path::new(&args[4]))?;
        serde_json::to_writer(std::fs::File::create_new(&args[5])?,&out)?;
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("forward-score") {
        if args.len()<4{return Err("usage: metroflow-qim-trip-report forward-score PREDICTION OUTPUT_JSON JSONL...".into());}
        let paths:Vec<_>=args[3..].iter().map(PathBuf::from).collect();
        let out=forward_score::run(Path::new(&args[1]),&paths)?;
        serde_json::to_writer(std::fs::File::create_new(&args[2])?,&out)?;
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("r1-summary") {
        if args.len()!=5{return Err("usage: metroflow-qim-trip-report r1-summary R1 T04 G4C OUTPUT_JSON".into());}
        let out=r1_summary::run(Path::new(&args[1]),Path::new(&args[2]),Path::new(&args[3]))?;
        serde_json::to_writer(std::fs::File::create_new(&args[4])?,&out)?;
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("r1-bottleneck") {
        if args.len()!=5{return Err("usage: metroflow-qim-trip-report r1-bottleneck R1 T04 G4C OUTPUT_JSON".into());}
        let out=r1_bottleneck::run(Path::new(&args[1]),Path::new(&args[2]),Path::new(&args[3]))?;
        serde_json::to_writer(std::fs::File::create_new(&args[4])?,&out)?;
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("r1-metrics") {
        if args.len()<3{return Err("usage: metroflow-qim-trip-report r1-metrics OUTPUT_JSON JSON...".into());}
        let paths:Vec<_>=args[2..].iter().map(PathBuf::from).collect();
        let out=r1_metrics::run(&paths)?;
        serde_json::to_writer(std::fs::File::create_new(&args[1])?,&out)?;
        return Ok(());
    }
    if args.first().and_then(|v|v.to_str())==Some("routing-summary"){
        if args.len()!=3{return Err("usage: metroflow-qim-trip-report routing-summary DIR OUTPUT_JSON".into());}
        let out=routing_summary::run(Path::new(&args[1]))?;
        serde_json::to_writer(std::fs::File::create_new(&args[2])?,&out)?;
        return Ok(());
    }
    if args.first().and_then(|v| v.to_str()) == Some("od-access") {
        if args.len() < 3 { return Err("usage: metroflow-qim-trip-report od-access OUTPUT_JSON CSV...".into()); }
        let pairs=args[2..].par_iter().map(|p|{
            let path=Path::new(p);
            let name=path.file_name().and_then(|x|x.to_str()).and_then(|x|x.strip_suffix(".od.csv")).ok_or("expected .od.csv")?;
            Ok((name.to_owned(),od_access::run(path)?))
        }).collect::<Res<Vec<_>>>()?;
        let n=pairs.len();
        let rows:BTreeMap<_,_>=pairs.into_iter().collect();
        if rows.len()!=n{return Err("duplicate OD run".into());}
        serde_json::to_writer(std::fs::File::create_new(&args[1])?, &rows)?;
        return Ok(());
    }
    if matches!(args.first().and_then(|v| v.to_str()), Some("routing-stats" | "routing-full")) {
        let full = args[0].to_str() == Some("routing-full");
        if args.len() < 3 {
            return Err("usage: metroflow-qim-trip-report routing-stats OUTPUT_JSON CSV...".into());
        }
        let mut rows: Vec<_> = args[2..]
            .par_iter()
            .map(|p| {
                let path = Path::new(p);
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.strip_suffix(".trips.csv"))
                    .ok_or("expected named .trips.csv")?;
                Ok((name.to_owned(), if full {routing_stats::run_full(path)?} else {routing_stats::run(path)?}))
            })
            .collect::<Res<Vec<_>>>()?;
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        if rows.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err("duplicate routing run name".into());
        }
        let result: BTreeMap<_, _> = rows.into_iter().collect();
        fs::write(&args[1], serde_json::to_vec_pretty(&result)?)?;
        return Ok(());
    }
    if args.first().and_then(|v| v.to_str()) == Some("od") {
        if args.len() != 5 {
            return Err("usage: metroflow-qim-trip-report od DIR RUN_X RUN_Y OUTPUT_JSON".into());
        }
        let x = args[2].to_str().ok_or("invalid run name")?;
        let y = args[3].to_str().ok_or("invalid run name")?;
        let out = od::compare(Path::new(&args[1]), x, y)?;
        fs::write(&args[4], serde_json::to_vec_pretty(&out)?)?;
        return Ok(());
    }
    if args.len() != 3 {
        return Err("usage: metroflow-qim-trip-report l1|l3 INPUT_DIRECTORY OUTPUT_JSON".into());
    }
    let cmd = args[0].to_str().ok_or("invalid mode")?;
    let suffix = match cmd {
        "l1" => ".json",
        "l3" => ".trips.csv",
        _ => return Err("unknown report".into()),
    };
    let dir = PathBuf::from(&args[1]);
    let mut names = Vec::new();
    for e in fs::read_dir(&dir)? {
        let name = e?.file_name();
        let name = name.to_str().ok_or("invalid input name")?;
        if let Some(stem) = name.strip_suffix(suffix) {
            if cmd != "l1" || !stem.starts_with("RS_") {
                names.push(stem.to_owned());
            }
        }
    }
    names.sort();
    let out = if cmd == "l1" {
        l1(&dir, &names)?
    } else {
        serde_json::to_value(
            names
                .par_iter()
                .map(|n| Ok((n, l3_day(&dir, n)?)))
                .collect::<Res<BTreeMap<_, _>>>()?,
        )?
    };
    fs::write(&args[2], serde_json::to_vec_pretty(&out)?)?;
    Ok(())
}
