//! Verify a read-only native replay before publishing its vehicle class observations.
use metroflow_control::{file_sha, read_json, require, sha, Result};
use serde_json::{json, Value};
use std::{
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, BufWriter, Write},
    path::Path,
};

const FIELDS: [&str; 6] = [
    "car_on_road",
    "freight_on_road",
    "bus_on_road",
    "car_pending_entry",
    "freight_pending_entry",
    "bus_pending_entry",
];

fn records(path: &Path) -> Result<Vec<Value>> {
    require(
        fs::metadata(path).map_err(|e| e.to_string())?.len() <= 64 * 1024 * 1024,
        "stream exceeds 64 MiB",
    )?;
    BufReader::new(File::open(path).map_err(|e| e.to_string())?)
        .lines()
        .map(|line| {
            serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        })
        .collect()
}

fn digest(path: &Path, value: &Value) -> Result<()> {
    require(
        Some(file_sha(path)?.as_str()) == value.as_str(),
        "file digest mismatch",
    )
}

fn row<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T> {
    serde_json::from_value(value.clone()).map_err(|e| e.to_string())
}

// Independent census from the complete original vehicle-trip table, not the
// replay observer. Samples are committed endpoints before source offers tied
// to the reporting time; an earlier offer remains live until road exit.
fn trip_census(path: &Path) -> Result<[[u64; 3]; 48]> {
    let mut census = [[0u64; 3]; 48];
    let mut table = BufReader::new(File::open(path).map_err(|e| e.to_string())?).lines();
    let header = table
        .next()
        .ok_or("empty vehicle trip table")?
        .map_err(|e| e.to_string())?;
    require(header == "id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered", "unknown trip table columns")?;
    for line in table {
        let line = line.map_err(|e| e.to_string())?;
        let cols: Vec<_> = line.split(',').collect();
        require(cols.len() == 18, "unexpected vehicle trip row width")?;
        let class: usize = cols[1].parse().map_err(|_| "invalid trip table class")?;
        let offer: f64 = cols[10]
            .parse()
            .map_err(|_| "invalid trip table offer time")?;
        let exit: f64 = cols[11]
            .parse()
            .map_err(|_| "invalid trip table exit time")?;
        require(
            class < 3
                && (offer.is_nan() || offer >= 0. && offer.is_finite())
                && (exit.is_nan() || exit.is_finite() && offer.is_finite() && exit >= offer),
            "invalid trip table state or timing",
        )?;
        for (i, counts) in census.iter_mut().enumerate() {
            let time = 1800. * (i + 1) as f64;
            if offer.is_finite() && offer < time && (exit.is_nan() || exit > time) {
                counts[class] += 1;
            }
        }
    }
    Ok(census)
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().collect();
    require(
        args.len() == 4,
        "usage: metroflow-vehicle-stock-review ORIGINAL_RUN REPLAY_RUN NEW_OUTPUT_JSON",
    )?;
    let original = Path::new(&args[1]);
    let replay = Path::new(&args[2]);
    let output = Path::new(&args[3]);
    let original_day = read_json(&original.join("day.json"))?;
    let replay_day = read_json(&replay.join("day.json"))?;
    let original_verified = read_json(&original.join("verified.json"))?;
    let original_launch = read_json(&original.join("launch.json"))?;
    let process = read_json(&replay.join("process.json"))?;
    require(
        original_verified["pass_scoped"] == true,
        "unverified original",
    )?;
    digest(&original.join("day.json"), &original_verified["day_sha256"])?;
    require(
        process["returncode"] == 0
            && process["binary_unchanged"] == true
            && process["inputs_unchanged"] == true,
        "replay process not verified",
    )?;
    digest(
        &original.join("launch.json"),
        &process["original_launch_sha256"],
    )?;
    require(
        process["inputs"] == original_launch["inputs"],
        "replay input bindings differ",
    )?;
    let inputs = process["inputs"].as_object().ok_or("missing inputs")?;
    let manifest_path = inputs
        .keys()
        .find(|p| p.ends_with("/manifest.json"))
        .ok_or("missing manifest input")?;
    for (path, expected) in inputs {
        digest(Path::new(path), expected)?;
    }
    let manifest = read_json(Path::new(manifest_path))?;
    let link_ids = &manifest["static"]["link_ids"];
    let link_count = link_ids.as_array().ok_or("missing links")?.len();
    let link_ids_sha256 = sha(&serde_json::to_vec(link_ids).map_err(|e| e.to_string())?);
    require(
        link_count > 0 && link_count <= 20_000,
        "unsupported link count",
    )?;
    let groups = manifest["static"]["groups"]
        .as_array()
        .ok_or("missing physical link groups")?;
    require(
        groups.len() == link_count,
        "physical link length registry count",
    )?;
    let lengths: Vec<f64> = groups
        .iter()
        .map(|g| {
            g[0].as_f64()
                .filter(|x| x.is_finite() && *x > 0.)
                .ok_or_else(|| "invalid physical link length".to_owned())
        })
        .collect::<Result<_>>()?;
    let old = records(&original.join("stdout"))?;
    let new = records(&replay.join("stdout"))?;
    require(
        old.len() == 50 && new.len() == old.len(),
        "expected 48 committed samples",
    )?;
    let mut header = new[0].clone();
    let h = header.as_object_mut().ok_or("invalid header")?;
    require(
        h.remove("class_stock_fields") == Some(json!(FIELDS)),
        "class field contract mismatch",
    )?;
    require(
        h.remove("class_stock_scope").is_some(),
        "missing class stock scope",
    )?;
    require(
        header == old[0],
        "old/new header differs outside class observations",
    )?;
    require(
        header["link_count"] == link_count && header["link_ids_sha256"] == link_ids_sha256,
        "native link identity mismatch",
    )?;
    let trip_census = trip_census(&original.join("trips.csv"))?;
    let mut aggregate = vec![[0u64; 4]; link_count];
    let mut frames = Vec::with_capacity(48);
    for i in 1..=48 {
        let mut observed = new[i].clone();
        let stock_value = observed
            .as_object_mut()
            .ok_or("missing frame")?
            .remove("class_stock")
            .ok_or("class stock absent")?;
        require(
            observed == old[i],
            "replay measured aggregate/adaptive frame differs",
        )?;
        require(
            observed["kind"] == "frame"
                && observed["seq"] == i - 1
                && observed["time_s"].as_f64() == Some(1800. * i as f64),
            "frame sequence",
        )?;
        let rows = observed["rows"]
            .as_array()
            .ok_or("missing aggregate rows")?;
        match observed["encoding"].as_str() {
            Some("dense") => {
                require(rows.len() == link_count, "dense row count")?;
                for (slot, raw) in aggregate.iter_mut().zip(rows) {
                    *slot = row(raw)?;
                }
            }
            Some("delta") => {
                require(i > 1, "first frame must be dense")?;
                for pair in rows {
                    let n = pair[0].as_u64().ok_or("invalid delta index")? as usize;
                    *aggregate.get_mut(n).ok_or("delta index outside links")? = row(&pair[1])?;
                }
            }
            _ => return Err("unsupported aggregate encoding".into()),
        }
        let stocks: Vec<[u64; 6]> = row(&stock_value)?;
        require(stocks.len() == link_count, "class stock link count")?;
        let mut totals = [0u64; 6];
        for (stock, expected) in stocks.iter().zip(&aggregate) {
            require(
                stock.iter().all(|v| *v <= (1 << 53) - 1),
                "class count outside exact domain",
            )?;
            require(
                stock[..3].iter().sum::<u64>() == expected[0]
                    && stock[3..].iter().sum::<u64>() == expected[1],
                "class stock/link aggregate mismatch",
            )?;
            for (sum, value) in totals.iter_mut().zip(stock) {
                *sum += value;
            }
        }
        require(
            Some(totals[..3].iter().sum()) == observed["total_atoms"].as_u64()
                && Some(totals[3..].iter().sum()) == observed["total_pending"].as_u64(),
            "class stock/global aggregate mismatch",
        )?;
        require(
            (0..3).all(|k| totals[k] + totals[3 + k] == trip_census[i - 1][k]),
            "class stock differs from independent original trip census",
        )?;
        let density_by_class: Vec<[f64; 3]> = stocks
            .iter()
            .zip(&lengths)
            .map(|(r, length)| std::array::from_fn(|k| (r[k] as f64 * 1000.) / length))
            .collect();
        let state_sha = original_day["state_digests"]
            .as_array()
            .ok_or("state anchors unavailable")?
            .iter()
            .find(|d| d["time_s"] == observed["time_s"])
            .map(|d| d["sha256"].clone())
            .unwrap_or(Value::Null);
        frames.push(json!({"time_s": observed["time_s"], "rows": stocks,
            "totals": totals, "density_by_class": density_by_class, "state_sha256": state_sha}));
    }
    let end = &new[49];
    require(
        end["kind"] == "end" && end["frames"] == 48 && end["time_s"].as_f64() == Some(86400.),
        "missing replay completion",
    )?;
    for key in [
        "kind",
        "schema",
        "time_s",
        "frames",
        "state_sha256",
        "checkpoint",
    ] {
        require(end[key] == old[49][key], "terminal state/frame differs")?;
    }
    digest(&original.join("day.json"), &old[49]["receipt_sha256"])?;
    digest(&replay.join("day.json"), &end["receipt_sha256"])?;
    require(
        original_verified["state_sha256"] == end["state_sha256"],
        "original final digest differs",
    )?;
    require(
        original_day["state_digests"] == replay_day["state_digests"],
        "native state anchors differ",
    )?;
    require(
        process["binary_sha256"] == replay_day["executable_sha256"],
        "replay executable binding",
    )?;
    for name in ["mid.bin", "trips.csv", "access_0.json"] {
        require(
            file_sha(&original.join(name))? == file_sha(&replay.join(name))?,
            &format!("original/replay bytes differ: {name}"),
        )?;
    }
    let result = json!({
        "schema": "metroflow_native_vehicle_class_review_v1",
        "status": "VERIFIED_MATCHED_REPLAY",
        "scope": "Observed resident and source-pending road vehicle counts by trip class. No individual positions, no interpolation.",
        "fields": FIELDS, "density_fields": ["car_vehicles_per_km", "freight_vehicles_per_km", "bus_vehicles_per_km"], "link_ids": link_ids, "link_ids_sha256": link_ids_sha256,
        "manifest_sha256": header["manifest_sha256"], "city_identity": header["city_identity"],
        "state_sha256": end["state_sha256"], "frames": frames, "frame_count": 48,
        "link_frame_checks": link_count * 48, "original_trip_table_class_census_checks": 48 * 3, "trip_census_policy": "offer < sample time, no exit by sample time", "original_executable_sha256": original_day["executable_sha256"],
        "replay_executable_sha256": replay_day["executable_sha256"],
        "observer_source_sha256": process["observer_source_sha256"], "replay_process_sha256": file_sha(&replay.join("process.json"))?,
        "original_stream_sha256": file_sha(&original.join("stdout"))?, "replay_stream_sha256": file_sha(&replay.join("stdout"))?,
        "original_receipt_sha256": old[49]["receipt_sha256"], "replay_receipt_sha256": end["receipt_sha256"],
        "matched_bytes": {"mid.bin": file_sha(&replay.join("mid.bin"))?,
            "trips.csv": file_sha(&replay.join("trips.csv"))?, "access_0.json": file_sha(&replay.join("access_0.json"))?}
    });
    let mut out = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)
            .map_err(|e| e.to_string())?,
    );
    serde_json::to_writer(&mut out, &result).map_err(|e| e.to_string())?;
    out.write_all(b"\n")
        .and_then(|_| out.flush())
        .map_err(|e| e.to_string())?;
    println!(
        "VERIFIED_MATCHED_REPLAY {} frames x {} links",
        48, link_count
    );
    Ok(())
}
