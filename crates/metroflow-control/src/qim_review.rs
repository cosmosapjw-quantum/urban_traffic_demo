//! Native review projection: validate recorded states, derive observables, export.
use crate::{file_sha, read_json, require, sha, Result};
use serde_json::{json, Value};
use std::{
    fs::{self, OpenOptions},
    io::{BufWriter, Write},
    path::Path,
};
const SAFE: u64 = (1u64 << 53) - 1;
type Row = [u64; 4];
fn n(v: &Value) -> Result<u64> {
    if let Some(x) = v.as_u64() {
        return if x <= SAFE {
            Ok(x)
        } else {
            Err("count exceeds exact range".into())
        };
    }
    let x = f(v)?;
    require(
        x >= 0. && x <= SAFE as f64 && x.fract() == 0.,
        "invalid exact nonnegative count",
    )?;
    Ok(x as u64)
}
fn f(v: &Value) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or("invalid finite scalar".into())
}
fn arr(v: &Value) -> Result<&Vec<Value>> {
    v.as_array().ok_or("missing array".into())
}
fn row(v: &Value) -> Result<Row> {
    let a = arr(v)?;
    require(a.len() == 4, "stream row width")?;
    Ok([n(&a[0])?, n(&a[1])?, n(&a[2])?, n(&a[3])?])
}
fn sum(v: &Value) -> Result<u64> {
    arr(v)?.iter().try_fold(0u64, |a, b| {
        a.checked_add(n(b)?).ok_or("count sum overflow".into())
    })
}
fn write_json(p: &Path, v: &Value) -> Result<()> {
    let mut w = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(p)
            .map_err(|e| e.to_string())?,
    );
    serde_json::to_writer_pretty(&mut w, v).map_err(|e| e.to_string())?;
    w.write_all(b"\n")
        .and_then(|_| w.flush())
        .map_err(|e| e.to_string())
}
fn bound_read(p: &Path, expected: &str) -> Result<Vec<u8>> {
    require(
        fs::metadata(p).map_err(|e| e.to_string())?.len() <= 64 * 1024 * 1024,
        "review input exceeds 64MiB",
    )?;
    let b = fs::read(p).map_err(|e| e.to_string())?;
    require(sha(&b) == expected, "review input SHA mismatch")?;
    Ok(b)
}
fn decode_rows(record: &Value, previous: &[Row], first: bool) -> Result<Vec<Row>> {
    let raw = arr(&record["rows"])?;
    match record["encoding"].as_str() {
        Some("dense") => {
            require(raw.len() == previous.len(), "dense registry mismatch")?;
            raw.iter().map(row).collect()
        }
        Some("delta") => {
            require(!first, "first frame must be dense")?;
            let mut out = previous.to_vec();
            let mut last = None;
            for a in raw {
                let a = arr(a)?;
                require(a.len() == 2, "delta width")?;
                let i = n(&a[0])? as usize;
                require(
                    i < out.len() && last.is_none_or(|p| i > p),
                    "delta indices invalid or unordered",
                )?;
                out[i] = row(&a[1])?;
                require(out[i] != previous[i], "redundant delta")?;
                last = Some(i);
            }
            Ok(out)
        }
        _ => Err("unknown frame encoding".into()),
    }
}
fn validate_rows(
    now: &[Row],
    prev: &[Row],
    lengths: &[f64],
    dt: f64,
) -> Result<(Vec<[f64; 3]>, u64, u64, u64, usize, f64)> {
    require(
        now.len() == prev.len() && now.len() == lengths.len() && dt > 0.,
        "frame dimensions or interval",
    )?;
    let (mut total, mut pending, mut maximum, mut nonempty, mut maxrho) =
        (0u64, 0u64, 0u64, 0usize, 0f64);
    let mut metrics = Vec::with_capacity(now.len());
    for ((r, p), length) in now.iter().zip(prev).zip(lengths) {
        require(
            r[2].checked_sub(r[3]) == Some(r[0]),
            "link conservation N != E-X",
        )?;
        require(r[2] >= p[2] && r[3] >= p[3], "cumulative count decreased")?;
        let residual = r[0] as i128 - p[0] as i128 - (r[2] - p[2]) as i128 + (r[3] - p[3]) as i128;
        require(residual == 0, "interval conservation residual")?;
        require(
            length.is_finite() && *length > 0.,
            "invalid physical length",
        )?;
        let rho = 1000. * r[0] as f64 / length;
        let metrics_row = [rho, (r[3] - p[3]) as f64 / dt, (r[2] - p[2]) as f64 / dt];
        require(
            metrics_row.iter().all(|x| x.is_finite()),
            "nonfinite observable",
        )?;
        metrics.push(metrics_row);
        total = total.checked_add(r[0]).ok_or("total overflow")?;
        pending = pending.checked_add(r[1]).ok_or("pending overflow")?;
        maximum = maximum.max(r[0]);
        nonempty += usize::from(r[0] > 0);
        maxrho = maxrho.max(rho);
    }
    require(
        total <= SAFE && pending <= SAFE,
        "summary outside exact count range",
    )?;
    Ok((metrics, total, pending, maximum, nonempty, maxrho))
}
pub fn command(a: &[String]) -> Result<Value> {
    require(a.len()==10,"usage: metroflow qim-review CITY CITY_SHA MANIFEST MANIFEST_SHA RECEIPT RECEIPT_SHA STREAM STREAM_SHA NEW_OUT LABEL")?;
    let out = Path::new(&a[8]);
    require(!out.exists(), "review output must be new")?;
    let mut geometry = crate::qim_spatial::review_geometry(&a[..4])?;
    let r: Value =
        serde_json::from_slice(&bound_read(Path::new(&a[4]), &a[5])?).map_err(|e| e.to_string())?;
    require(
        r["schema"] == "metroflow_qim_receipt_v1"
            && r["manifest_sha256"] == a[3]
            && r["replica_scale"] == 1,
        "receipt binding or unit replica",
    )?;
    let static_id = geometry["manifest_static_identity"]
        .as_str()
        .ok_or("static id")?;
    let ident = r["original_identity"].as_str().ok_or("original id")?;
    require(
        ident.starts_with(&format!("native-whole-v1:{static_id}:")),
        "fresh native receipt static binding",
    )?;
    let data = bound_read(Path::new(&a[6]), &a[7])?;
    require(data.last() == Some(&b'\n'), "stream must end with newline")?;
    let mut lines = data.split(|x| *x == b'\n').filter(|s| !s.is_empty());
    let parse = |b: &[u8]| -> Result<Value> {
        require(b.len() <= 4 * 1024 * 1024, "record exceeds 4MiB")?;
        serde_json::from_slice(b).map_err(|e| e.to_string())
    };
    let h = parse(lines.next().ok_or("empty stream")?)?;
    let end = f(&r["time_s"])?;
    let step = f(&r["step_s"])?;
    let interval = f(&h["interval_s"])?;
    require(
        h["kind"] == "header"
            && h["schema"] == "metroflow_qim_stream_v1"
            && h["manifest_sha256"] == a[3]
            && h["manifest_static_identity"] == geometry["manifest_static_identity"]
            && h["city_identity"] == geometry["city_identity"]
            && h["link_ids_sha256"] == geometry["link_ids_sha256"]
            && h["model_identity"] == r["model_identity"]
            && h["run_spec"] == r["run_spec"]
            && f(&h["end_s"])? == end
            && f(&h["step_s"])? == step
            && step == f(&geometry["step_s"])?,
        "stream header binding",
    )?;
    require(
        end > 0.
            && end <= 86400.
            && step > 0.
            && interval > 0.
            && interval <= 86400.
            && end.fract() == 0.
            && (step.fract() == 0. || step == 2.5 || step == 1.25)
            && interval.fract() == 0.
            && end % step == 0.
            && interval % step == 0.,
        "unsupported observation grid",
    )?;
    let expected = (end / interval).ceil() as usize;
    let lengths = arr(&geometry["links"])?
        .iter()
        .map(|l| f(&l["length_m"]))
        .collect::<Result<Vec<_>>>()?;
    let count = lengths.len();
    require(
        count > 0
            && count <= 20000
            && expected <= 288
            && n(&h["link_count"])? as usize == count
            && n(&h["expected_frames"])? as usize == expected,
        "stream limits/counts",
    )?;
    require(
        h["row_fields"]
            == json!([
                "atoms_on_road",
                "pending_atoms",
                "entered_atoms",
                "exited_atoms"
            ]),
        "row semantics",
    )?;
    let (mut previous, mut frames, mut time, mut final_record) =
        (vec![[0; 4]; count], Vec::new(), 0., None);
    let (mut peak, mut peak_atoms) = (0usize, 0u64);
    for bytes in lines {
        require(final_record.is_none(), "trailing record after end")?;
        let mut v = parse(bytes)?;
        if v["kind"] == "end" {
            final_record = Some(v);
            continue;
        }
        require(
            v["kind"] == "frame"
                && frames.len() < expected
                && n(&v["seq"])? as usize == frames.len(),
            "frame sequence",
        )?;
        let t = f(&v["time_s"])?;
        require(
            t == ((frames.len() + 1) as f64 * interval).min(end) && t > time,
            "frame physical time",
        )?;
        let rows = decode_rows(&v, &previous, frames.is_empty())?;
        let (metrics, total, pending, maximum, nonempty, maxrho) =
            validate_rows(&rows, &previous, &lengths, t - time)?;
        let changed = if frames.is_empty() {
            count
        } else {
            rows.iter().zip(&previous).filter(|(a, b)| a != b).count()
        };
        require(
            n(&v["total_atoms"])? == total
                && n(&v["total_pending"])? == pending
                && n(&v["max_atoms"])? == maximum
                && n(&v["nonempty_links"])? as usize == nonempty
                && n(&v["changed_count"])? as usize == changed,
            "native summary mismatch",
        )?;
        v["link_metrics"] = json!(metrics);
        v["max_density_vehicles_per_km"] = json!(maxrho);
        v["interval_start_s"] = json!(time);
        v["state_sha256"] = Value::Null;
        v["max_abs_link_interval_residual_atoms"] = json!(0);
        if total > peak_atoms {
            peak = frames.len();
            peak_atoms = total
        }
        let minute = arr(&r["series_per_minute"])?
            .iter()
            .find(|m| m[0].as_f64() == Some(t))
            .ok_or("missing matching native minute observation")?;
        require(
            f(&minute[1])? == total as f64 && f(&minute[2])? == pending as f64,
            "stream/minute stock mismatch",
        )?;
        if let Some(anchor) = arr(&r["state_digests"])?
            .iter()
            .find(|d| d["time_s"].as_f64() == Some(t) && d.get("cells").is_some())
        {
            for (k, key) in ["mass", "pending", "entered", "exited"].iter().enumerate() {
                let values = arr(&anchor["cells"][key])?;
                require(values.len() == count, "anchor cell shape")?;
                for (i, value) in values.iter().enumerate() {
                    require(
                        f(value)? == rows[i][k] as f64,
                        "stream/anchor cells mismatch",
                    )?;
                }
            }
            v["state_sha256"] = anchor["sha256"].clone();
        }
        frames.push(v);
        previous = rows;
        time = t;
    }
    let e = final_record.ok_or("missing successful end marker")?;
    require(
        e["schema"] == "metroflow_qim_stream_v1"
            && f(&e["time_s"])? == end
            && frames.len() == expected
            && time == end
            && e["receipt_sha256"] == a[5]
            && n(&e["frames"])? as usize == expected,
        "incomplete stream or receipt seal",
    )?;
    let final_digest = arr(&r["state_digests"])?
        .last()
        .ok_or("missing final digest")?;
    require(
        f(&final_digest["time_s"])? == end && e["state_sha256"] == final_digest["sha256"],
        "final canonical digest mismatch",
    )?;
    frames.last_mut().unwrap()["state_sha256"] = e["state_sha256"].clone();
    let offered = sum(&r["vehicles"]["offered"])?;
    let complete = sum(&r["vehicles"]["completed"])?;
    let onroad = n(&r["vehicles"]["on_road"])?;
    let pending = n(&r["vehicles"]["pending_entry"])?;
    require(
        offered == complete + onroad + pending,
        "terminal vehicle ledger",
    )?;
    let requested = sum(&r["persons"]["requested"])?;
    let pcomplete = sum(&r["persons"]["completed"])?;
    let released = sum(&r["persons"]["released"])?;
    require(
        pcomplete <= released && released <= requested,
        "person balance ordering",
    )?;
    let probes=r.get("route_probes").cloned().unwrap_or(json!({"status":"not_recorded","records":[],"instantaneous_reference_cost_s":null,"reason":"producer did not record route decisions"}));
    let stats = json!({"population":geometry["population"],"vehicle_offered_total":offered,"vehicle_completed_total":complete,
        "person_requested_total":requested,"person_completed_total":pcomplete,"person_unfinished_total":requested-pcomplete,
        "person_released_unfinished_total":released-pcomplete,"person_unreleased_total":requested-released,
        "departure_switches":r["route_choice"]["counters"]["departure_switches"],
        "outward_mean_s":r["car_travel_time_s"]["outward_release_to_completion"]["mean"],
        "outward_p95_s":r["car_travel_time_s"]["outward_release_to_completion"]["p95"],
        "outward_max_s":r["car_travel_time_s"]["outward_release_to_completion"]["max"]});
    let mut summary = json!({"schema":"metroflow_q05_review_summary_v1","label":a[9],"stats":stats,
        "scope":"actual unit-replica QIM-KW evolved city; person journeys are not unique residents",
        "inputs":{"city":{"path":a[0],"sha256":a[1]},"manifest":{"path":a[2],"sha256":a[3]},
            "receipt":{"path":a[4],"sha256":a[5]},"stream":{"path":a[6],"sha256":a[7]}},
        "city_identity":geometry["city_identity"],"calendar_content_sha256":geometry["calendar_content_sha256"],
        "schedule_identity":geometry["schedule_identity"],"manifest_static_identity":geometry["manifest_static_identity"],
        "model_identity":r["model_identity"],"run_spec":r["run_spec"],"producer_sha256":r["executable_sha256"],
        "final_state_sha256":e["state_sha256"],"horizon_s":end,"step_s":step,"observation_interval_s":interval,
        "frame_count":expected,"directed_links":count,"link_frame_checks":count*expected,"peak_frame_index":peak,
        "peak_observed_atoms":peak_atoms,"max_abs_link_balance_residual_atoms":0,"max_abs_link_interval_residual_atoms":0,
        "terminal_vehicle_balance_residual_atoms":0,"density_scope":"unit-replica vehicle atoms per km of directed link, all lanes combined",
        "flow_scope":"boundary crossings divided by physical observation interval; initial counters are zero",
        "mean_speed_m_s":null,"mean_speed_status":"not_observed",
        "mean_speed_reason":"No matched per-link distance/time measurements; boundary flow divided by endpoint stock is not used as speed.",
        "windows":geometry["windows"],"overlay_link_ids":geometry["overlay_link_ids"],"overlay_geometry":geometry["overlay_geometry"],
        "wall_s":r["wall_s"],"peak_rss_bytes":r["peak_rss_bytes"],
        "resource_limits_met":f(&r["wall_s"])?<=7200.&&n(&r["peak_rss_bytes"])?<=8*1024u64.pow(3)});
    for key in [
        "vehicles",
        "persons",
        "cargo_kg",
        "product",
        "freight",
        "road_totals",
        "road_ledger_by_class",
        "car_travel_time_s",
        "route_choice",
        "multimodal_access_city",
        "clock_event_audit",
        "causal_event_audit",
        "offer_entry_audit",
    ] {
        summary[key] = r[key].clone();
    }
    geometry["schema"] = json!("metroflow_qim_spatial_v1");
    geometry["scope"] = json!("actual committed native states; sample-and-hold presentation");
    geometry["source_sha256"] = json!(a[5]);
    geometry["stream_sha256"] = json!(a[7]);
    geometry["model_identity"] = r["model_identity"].clone();
    geometry["run_spec"] = r["run_spec"].clone();
    geometry["producer_sha256"] = r["executable_sha256"].clone();
    geometry["time_s"] = json!(end);
    geometry["replica_scale"] = json!(1);
    geometry["link_count"] = json!(count);
    geometry["row_fields"] = h["row_fields"].clone();
    geometry["unobserved_digest_times_s"] = json!([]);
    geometry["review"] = json!({"label":a[9],"population":geometry["population"],"physical_step_s":step,"observation_interval_s":interval,
        "information_refresh_s":if r["route_choice"]["active"]==true {r["route_choice"]["spec"].as_str().and_then(|s|s.split(';').find_map(|v|v.strip_prefix("route_update=").and_then(|t|t.parse::<f64>().ok())))}else{None},"enroute":r["run_spec"].as_str().is_some_and(|s|s.split(';').any(|field| field=="enroute=on")),"playback_mode":"sample-and-hold","speed_status":"not_observed",
        "sample_origin":"native_committed_state","overlay_link_ids":geometry["overlay_link_ids"],"peak_frame_index":peak,
        "summary":stats,"metric_fields":["density_vehicles_per_km","outflow_vehicles_per_s","inflow_vehicles_per_s"]});
    fs::create_dir_all(out).map_err(|e| e.to_string())?;
    let mut ts = BufWriter::new(
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(out.join("timeseries.jsonl"))
            .map_err(|e| e.to_string())?,
    );
    for v in &frames {
        serde_json::to_writer(&mut ts, v).map_err(|e| e.to_string())?;
        ts.write_all(b"\n").map_err(|e| e.to_string())?;
    }
    ts.flush().map_err(|e| e.to_string())?;
    geometry["frames"] = json!(frames);
    write_json(&out.join("spatial.json"), &geometry)?;
    write_json(&out.join("summary.json"), &summary)?;
    write_json(&out.join("route_probe.json"), &probes)?;
    let files=["spatial.json","summary.json","timeseries.jsonl","route_probe.json"].iter().map(|name|Ok((name.to_string(),json!({"sha256":file_sha(&out.join(name))?,"bytes":fs::metadata(out.join(name)).map_err(|e|e.to_string())?.len()})))).collect::<Result<serde_json::Map<String,Value>>>()?;
    let result = json!({"status":"VERIFIED","out":a[8],"frames":expected,"links":count,"link_frame_checks":count*expected,"files":files});
    write_json(&out.join("projection.json"), &result)?;
    Ok(result)
}
pub fn compare(a: &[String]) -> Result<Value> {
    require(a.len()==5,"usage: metroflow qim-review-compare BASE_OUT DETOUR_OUT BASE_MM DETOUR_MM NEW_COMPARISON_JSON")?;
    let l = read_json(&Path::new(&a[0]).join("summary.json"))?;
    let r = read_json(&Path::new(&a[1]).join("summary.json"))?;
    for key in [
        "city_identity",
        "calendar_content_sha256",
        "schedule_identity",
        "horizon_s",
        "step_s",
        "observation_interval_s",
        "frame_count",
        "producer_sha256",
    ] {
        require(l[key] == r[key], &format!("matched-pair mismatch: {key}"))?;
    }
    let model_base = |v: &Value| -> Result<String> {
        let m = v["model_identity"].as_str().ok_or("model identity")?;
        let (base, mm) = m
            .rsplit_once("+qim-mm-v3-")
            .ok_or("bound multimodal model identity")?;
        require(
            mm.len() == 12 && mm.bytes().all(|b| b.is_ascii_hexdigit()),
            "model multimodal digest",
        )?;
        Ok(base.to_owned())
    };
    require(
        model_base(&l)? == model_base(&r)?,
        "physical model identity differs",
    )?;
    let normalized_spec = |v: &Value| -> Result<Vec<String>> {
        Ok(v["run_spec"]
            .as_str()
            .ok_or("run spec")?
            .split(';')
            .filter(|s| !s.starts_with("mm="))
            .map(str::to_owned)
            .collect())
    };
    require(
        normalized_spec(&l)? == normalized_spec(&r)?,
        "physical or routing spec changed (only bound multimodal identity may differ)",
    )?;
    let load_manifest = |s: &Value| -> Result<Value> {
        let p = s["inputs"]["manifest"]["path"]
            .as_str()
            .ok_or("manifest path")?;
        let h = s["inputs"]["manifest"]["sha256"]
            .as_str()
            .ok_or("manifest sha")?;
        serde_json::from_slice(&bound_read(Path::new(p), h)?).map_err(|e| e.to_string())
    };
    let mut lm = read_json(Path::new(&a[2]))?;
    let mut rm = read_json(Path::new(&a[3]))?;
    for (mm, report) in [(&mut lm, &l), (&mut rm, &r)] {
        let id = crate::qim_spatial::seal(mm, "identity")?;
        require(
            mm["city_identity"] == report["city_identity"]
                && mm["manifest_static_identity"] == report["manifest_static_identity"],
            "multimodal source binding",
        )?;
        require(
            report["run_spec"]
                .as_str()
                .unwrap()
                .split(';')
                .filter_map(|s| s.strip_prefix("mm="))
                .collect::<Vec<_>>()
                == vec![id.as_str()],
            "multimodal spec binding",
        )?;
        for key in [
            "identity",
            "manifest_static_identity",
            "full_q04_initialization",
        ] {
            mm.as_object_mut().ok_or("multimodal object")?.remove(key);
        }
    }
    require(
        lm == rm,
        "multimodal service, behavior or demand input differs",
    )?;
    let lm = load_manifest(&l)?;
    let rm = load_manifest(&r)?;
    require(
        lm["calendar"] == rm["calendar"],
        "OD/calendar input differs",
    )?;
    let ls = lm["static"].as_object().ok_or("static")?;
    let rs = rm["static"].as_object().ok_or("static")?;
    require(ls.len() == rs.len(), "static keys differ")?;
    let allowed = [
        "allowed_turns",
        "groups",
        "identity",
        "incoming",
        "link_ids",
        "route_arcs",
        "route_costs",
        "signals",
    ];
    let changed = ls
        .iter()
        .filter(|(k, v)| rs.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .collect::<Vec<_>>();
    require(
        changed.iter().all(|k| allowed.contains(&k.as_str())),
        "unrelated static intervention",
    )?;
    for key in ["groups", "link_ids", "route_arcs", "route_costs", "signals"] {
        let x = arr(&lm["static"][key])?;
        let y = arr(&rm["static"][key])?;
        require(
            y.len() == x.len() + 1 && y[..x.len()] == x[..],
            &format!("intervention must append one {key} row"),
        )?;
    }
    let bt = arr(&lm["static"]["allowed_turns"])?;
    let dt = arr(&rm["static"]["allowed_turns"])?;
    require(bt.iter().all(|x| dt.contains(x)), "old legal turns removed")?;
    let adaptive = l["run_spec"].as_str().is_some_and(|s| s.split(';').any(|x| x.starts_with("adaptive=")));
    let offered_equal = l["vehicles"]["offered"] == r["vehicles"]["offered"];
    // In the adaptive experiment a completed outward trip schedules its return. Bus and
    // freight continuation offers are likewise receiver outcomes of the fixed calendar.
    require(l["persons"]["requested"] == r["persons"]["requested"]
        && (adaptive || offered_equal), "same demand ledgers differ")?;
    let mut effects = serde_json::Map::new();
    for key in ["outward_mean_s", "outward_p95_s", "outward_max_s"] {
        let b = f(&l["stats"][key])?;
        let d = f(&r["stats"][key])?;
        effects.insert(key.into(),json!({"baseline":b,"detour":d,"difference_s":d-b,"relative_difference":if b!=0.{Some((d-b)/b)}else{None}}));
    }
    let mut v = json!({"schema":"metroflow_q05_review_comparison_v1","status":"VERIFIED_MATCHED_PAIR","calendar_exactly_equal":true,
        "multimodal_physical_inputs_equal":true,"physical_and_route_spec_equal_except_bound_mm_identity":true,
        "base_city_exactly_equal":l["inputs"]["city"]["sha256"]==r["inputs"]["city"]["sha256"],"changed_static_fields":changed,
        "added_link":rm["static"]["link_ids"].as_array().unwrap().last(),"arms":{"baseline":l,"detour":r},
        "travel_time_effects":effects,"interpretation":if l["run_spec"].as_str().is_some_and(|s| s.split(';').any(|v| v=="enroute=on")) { "Fixed OD and departures; en-route choice enabled. Mean and tail outcomes are reported separately." } else { "Fixed OD and departures; reactive departure-only choice. Mean and tail outcomes are distinct; this experiment is not a Braess-paradox proof." }});
    if adaptive {
        v["interpretation"] = json!("The exogenous OD/calendar and requested person legs match. Vehicle offers include return trips and service continuations triggered by earlier outcomes. Completed-trip statistics use each arm's own denominator.");
        v["realized_vehicle_offers"] = json!({"equal":offered_equal,
            "baseline":l["vehicles"]["offered"],"detour":r["vehicles"]["offered"]});
    }
    write_json(Path::new(&a[4]), &v)?;
    Ok(v)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_interval_balance_and_units() {
        let before = [[2, 0, 3, 1], [0, 4, 2, 2]];
        let after = [[1, 0, 4, 3], [2, 0, 4, 2]];
        let (m, t, p, _, _, rho) = validate_rows(&after, &before, &[100., 200.], 10.).unwrap();
        assert_eq!(m, vec![[10., 0.2, 0.1], [10., 0., 0.2]]);
        assert_eq!((t, p, rho), (3, 0, 10.));
        let mut broken = after;
        broken[0][0] = 2;
        assert!(validate_rows(&broken, &before, &[100., 200.], 10.).is_err());
        let mut decreasing = after;
        decreasing[0] = [0, 0, 0, 0];
        assert!(validate_rows(&decreasing, &before, &[100., 200.], 10.).is_err());
    }
    #[test]
    fn sparse_order_and_initial_frame() {
        let p = [[1, 0, 2, 1], [0, 0, 0, 0]];
        assert!(decode_rows(
            &json!({"encoding":"delta","rows":[[0,[0,0,2,2]]]}),
            &p,
            true
        )
        .is_err());
        assert_eq!(
            decode_rows(
                &json!({"encoding":"delta","rows":[[0,[0,0,2,2]]]}),
                &p,
                false
            )
            .unwrap()[0],
            [0, 0, 2, 2]
        );
        assert!(decode_rows(
            &json!({"encoding":"delta","rows":[[1,[1,0,1,0]],[1,[2,0,2,0]]]}),
            &p,
            false
        )
        .is_err());
        assert!(row(&json!([0, 0, 1.5, 0])).is_err());
        assert!(row(&json!([0, 0, 9007199254740992u64, 0])).is_err());
    }
}
