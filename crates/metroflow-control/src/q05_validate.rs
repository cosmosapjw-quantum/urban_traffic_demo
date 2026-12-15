//! Scope-bound, read-only comparison of the Q05 paired native runs and restart.
//! Only the requested new receipt is written; source/run files are never repaired here.
use crate::{file_sha, require, Result};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, OpenOptions},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    time::Instant,
};

const SCIENCE: [&str; 20] = [
    "persons",
    "vehicles",
    "cargo_kg",
    "product",
    "freight",
    "road_totals",
    "road_ledger_by_class",
    "car_travel_time_s",
    "multimodal",
    "multimodal_realized",
    "multimodal_access_city",
    "route_choice",
    "series_per_minute",
    "clock_event_audit",
    "causal_event_audit",
    "offer_entry_audit",
    "integerization",
    "calendar_legs",
    "calendar_totals_fluid",
    "unique_paths",
];
const OPTIONAL: [&str; 2] = ["qim_choice_by_purpose_hour", "qim_choice_by_purpose_od"];
const CSV_HEADER: &str = "id,mode,leg,orig_tag,final_tag,first_cell,last_cell,dep_switch,enroute_switches,release,offered,exit,complete,orig_mask,final_mask,orig_free_s,final_free_s,entered";
const BYTES: u64 = 8 * 1024u64.pow(3);

fn finite(v: &Value, name: &str) -> Result<f64> {
    v.as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| format!("{name}: finite number required"))
}
fn integer(v: &Value, name: &str) -> Result<u64> {
    v.as_u64()
        .ok_or_else(|| format!("{name}: nonnegative integer required"))
}
fn array<'a>(v: &'a Value, name: &str) -> Result<&'a Vec<Value>> {
    v.as_array()
        .ok_or_else(|| format!("{name}: array required"))
}
fn text<'a>(v: &'a Value, name: &str) -> Result<&'a str> {
    v.as_str().ok_or_else(|| format!("{name}: string required"))
}
fn hash(v: &Value, name: &str) -> Result<String> {
    let s = text(v, name)?;
    require(
        s.len() == 64
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        name,
    )?;
    Ok(s.to_owned())
}
fn read(path: &Path, files: &mut BTreeMap<PathBuf, Value>) -> Result<Value> {
    let size = fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .len();
    require(
        size <= 64 * 1024 * 1024,
        &format!("{}: JSON exceeds 64MiB", path.display()),
    )?;
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let value = serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    files.insert(
        path.to_path_buf(),
        json!({"sha256":crate::sha(&bytes),"bytes":size}),
    );
    Ok(value)
}
fn file_record(path: &Path, files: &mut BTreeMap<PathBuf, Value>) -> Result<String> {
    let sha = file_sha(path)?;
    files.insert(
        path.to_path_buf(),
        json!({"sha256":sha,"bytes":fs::metadata(path).map_err(|e|e.to_string())?.len()}),
    );
    Ok(sha)
}
fn same(a: &Value, b: &Value, field: &str) -> Result<()> {
    let x = a
        .get(field)
        .ok_or_else(|| format!("new missing scientific field {field}"))?;
    let y = b
        .get(field)
        .ok_or_else(|| format!("reference missing scientific field {field}"))?;
    require(x == y, &format!("scientific parity differs: {field}"))
}
fn compare_science(a: &Value, b: &Value) -> Result<Value> {
    for key in SCIENCE {
        same(a, b, key)?;
    }
    let mut present = Vec::new();
    let mut absent = Vec::new();
    for key in OPTIONAL {
        match (a.get(key), b.get(key)) {
            (None, None) => absent.push(key),
            (Some(x), Some(y)) if x == y => present.push(key),
            _ => {
                return Err(format!(
                    "optional scientific field presence/value differs: {key}"
                ))
            }
        }
    }
    let clean = |v: &Value| -> Result<Value> {
        let mut rows = array(&v["hourly"], "hourly")?.clone();
        require(rows.len() == 24, "full-day hourly length")?;
        for (i, row) in rows.iter_mut().enumerate() {
            let object = row.as_object_mut().ok_or("hourly row is not object")?;
            require(
                object.get("hour").and_then(Value::as_u64) == Some(i as u64),
                "hourly missing/duplicate/unordered hour",
            )?;
            require(object.remove("wall_s").is_some(), "hourly wall_s missing")?;
        }
        Ok(Value::Array(rows))
    };
    require(
        clean(a)? == clean(b)?,
        "hourly science differs after removing only wall_s",
    )?;
    Ok(
        json!({"required_fields":SCIENCE,"optional_fields_compared":present,
        "optional_fields_not_recorded":absent,"hourly_rows_compared":24,"hourly_excluded_fields":["wall_s"]}),
    )
}
fn digest_at(receipt: &Value, t: f64) -> Result<&Value> {
    let rows = array(&receipt["state_digests"], "state_digests")?;
    let mut found = None;
    let mut previous = -1.;
    for row in rows {
        let time = finite(&row["time_s"], "digest time_s")?;
        require(time > previous, "digest times not strictly ordered")?;
        previous = time;
        hash(&row["sha256"], "canonical state SHA")?;
        require(
            integer(&row["state_bytes"], "state_bytes")? > 0,
            "empty canonical state",
        )?;
        if time == t {
            found = Some(row);
        }
    }
    found.ok_or_else(|| format!("missing canonical digest at {t}s"))
}
fn canonical_at(full: &Value, partial: &Value, t: f64) -> Result<Value> {
    let a = digest_at(full, t)?;
    let b = digest_at(partial, t)?;
    same(a, b, "sha256")?;
    same(a, b, "state_bytes")?;
    require(
        finite(&partial["time_s"], "partial horizon")? == t,
        "partial horizon mismatch",
    )?;
    Ok(json!({"time_s":t,"sha256":a["sha256"],"state_bytes":a["state_bytes"]}))
}
fn resources(r: &Value) -> Result<Value> {
    let wall = finite(&r["wall_s"], "wall_s")?;
    let rss = integer(&r["peak_rss_bytes"], "peak_rss_bytes")?;
    require(
        wall >= 0. && wall <= 7200. && rss > 0 && rss <= BYTES,
        "native run exceeds7200s/8GiB measured bounds",
    )?;
    Ok(
        json!({"wall_s":wall,"peak_rss_bytes":rss,"wall_limit_s":7200,"peak_rss_limit_bytes":BYTES,
        "execution_exit_code":"not read by this scientific consumer; caller retains process receipt"}),
    )
}

struct Registry {
    ids: Vec<String>,
    arcs: Vec<(String, String)>,
    turns: BTreeSet<(usize, usize)>,
}
fn registry(m: &Value) -> Result<Registry> {
    let ids: Vec<String> = array(&m["static"]["link_ids"], "link ids")?
        .iter()
        .map(|v| text(v, "link id").map(str::to_owned))
        .collect::<Result<_>>()?;
    require(
        !ids.is_empty() && ids.len() <= 20000,
        "registry size outside1..20000",
    )?;
    let index: BTreeMap<_, _> = ids
        .iter()
        .enumerate()
        .map(|(i, s)| (s.as_str(), i))
        .collect();
    require(index.len() == ids.len(), "duplicate registry link")?;
    let mut arcs = vec![None; ids.len()];
    for row in array(&m["static"]["route_arcs"], "route arcs")? {
        let row = array(row, "route arc")?;
        require(row.len() == 3, "route arc width")?;
        let id = text(&row[0], "route arc link")?;
        let i = *index.get(id).ok_or("route arc outside registry")?;
        require(arcs[i].is_none(), "duplicate route arc")?;
        arcs[i] = Some((
            text(&row[1], "tail")?.to_owned(),
            text(&row[2], "head")?.to_owned(),
        ));
    }
    let arcs = arcs
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or("missing route arc")?;
    let mut turns = BTreeSet::new();
    for row in array(&m["static"]["allowed_turns"], "allowed turns")? {
        let row = array(row, "turn")?;
        require(row.len() == 2, "turn width")?;
        let a = *index
            .get(text(&row[0], "turn from")?)
            .ok_or("turn outside registry")?;
        let b = *index
            .get(text(&row[1], "turn to")?)
            .ok_or("turn outside registry")?;
        require(
            arcs[a].1 == arcs[b].0,
            "declared turn joins different nodes",
        )?;
        turns.insert((a, b));
    }
    Ok(Registry { ids, arcs, turns })
}
fn path(v: &Value, r: &Registry) -> Result<Vec<usize>> {
    let cells = array(v, "probe path")?
        .iter()
        .map(|x| {
            integer(x, "path index").and_then(|i| {
                require(i < r.ids.len() as u64, "probe path outside registry")?;
                Ok(i as usize)
            })
        })
        .collect::<Result<Vec<_>>>()?;
    require(
        !cells.is_empty() && cells.len() <= 20000,
        "empty/excessive probe path",
    )?;
    for pair in cells.windows(2) {
        require(
            r.arcs[pair[0]].1 == r.arcs[pair[1]].0 && r.turns.contains(&(pair[0], pair[1])),
            "probe path contains disconnected/forbidden turn",
        )?;
    }
    Ok(cells)
}

#[derive(Clone)]
struct Trip {
    id: u64,
    mode: u64,
    final_tag: u64,
    dep_switch: u64,
    enroute: u64,
    release: f64,
    offered: f64,
    exit: f64,
    complete: f64,
}
fn trip_rows(csv: &Path, wanted: &BTreeSet<u64>, expected: u64) -> Result<BTreeMap<u64, Trip>> {
    let file = fs::File::open(csv).map_err(|e| format!("{}: {e}", csv.display()))?;
    let mut lines = BufReader::new(file).lines();
    require(
        lines
            .next()
            .ok_or("empty trip table")?
            .map_err(|e| e.to_string())?
            == CSV_HEADER,
        "native trip CSV header differs",
    )?;
    let mut result = BTreeMap::new();
    let mut count = 0;
    for line in lines {
        let line = line.map_err(|e| e.to_string())?;
        require(line.len() <= 4096, "excessive trip row")?;
        let x: Vec<_> = line.split(',').collect();
        require(x.len() == 18, "native trip CSV row width")?;
        let int = |i: usize| {
            x[i].parse::<u64>()
                .map_err(|_| format!("invalid trip integer column{i}"))
        };
        let id = int(0)?;
        require(id == count, "trip CSV IDs not complete consecutive unique")?;
        count += 1;
        if !wanted.contains(&id) {
            continue;
        }
        let f = |i: usize| -> Result<f64> {
            let n = x[i]
                .parse::<f64>()
                .map_err(|_| format!("invalid trip time column{i}"))?;
            require(n.is_finite() || n.is_nan(), "infinite trip time")?;
            Ok(n)
        };
        let t = Trip {
            id,
            mode: int(1)?,
            final_tag: int(4)?,
            dep_switch: int(7)?,
            enroute: int(8)?,
            release: f(9)?,
            offered: f(10)?,
            exit: f(11)?,
            complete: f(12)?,
        };
        result.insert(id, t);
    }
    require(
        count == expected,
        "trip CSV count differs from native trips_created",
    )?;
    require(
        result.len() == wanted.len(),
        "selected probe trip missing from CSV",
    )?;
    Ok(result)
}
fn nullable(v: &Value, want: Option<f64>, name: &str) -> Result<()> {
    match want {
        Some(x) => require(
            finite(v, name)? == x,
            &format!("probe outcome mismatch: {name}"),
        ),
        None => require(
            v.is_null(),
            &format!("unobserved probe outcome must be null: {name}"),
        ),
    }
}
fn parameter(spec: &str, key: &str) -> Result<f64> {
    let target = format!("{key}=");
    let mut matches = spec
        .split(';')
        .filter_map(|s| s.strip_prefix(target.as_str()));
    let n = matches
        .next()
        .ok_or_else(|| format!("missing route parameter {key}"))?
        .parse::<f64>()
        .map_err(|_| format!("bad route parameter {key}"))?;
    require(
        matches.next().is_none() && n.is_finite(),
        &format!("bad/duplicate route parameter {key}"),
    )?;
    Ok(n)
}
fn probes(receipt: &Value, reg: &Registry, trips: &BTreeMap<u64, Trip>) -> Result<Value> {
    let p = &receipt["route_probes"];
    let c = &p["coverage"];
    let route = &receipt["route_choice"];
    require(
        p["schema"] == "metroflow_qim_route_probes_v1"
            && p["diagnostic_only"] == true
            && p["canonical_checkpoint_history_retained"] == false,
        "route probe schema/state scope",
    )?;
    require(
        p.get("instantaneous_reference_cost_s")
            .is_some_and(Value::is_null)
            && !text(
                &p["instantaneous_reference_cost_unavailable_reason"],
                "unavailable reason",
            )?
            .is_empty(),
        "unmeasured instantaneous reference must be explicit",
    )?;
    let horizon = finite(&receipt["time_s"], "probe horizon")?;
    require(
        finite(&c["recording_started_s"], "probe start")? == 0.
            && finite(&c["observed_through_s"], "probe end")? == horizon
            && c["outside_supported_day"] == 0
            && c["record_limit"] == 48
            && c["hour_width_s"] == 3600
            && c["path_cell_limit_per_path"] == 20000,
        "probe coverage domain",
    )?;
    require(
        c["evaluations_seen"] == route["counters"]["departure_evaluations"]
            && c["switches_seen"] == route["counters"]["departure_switches"],
        "probe aggregate coverage differs from actual routing counters",
    )?;
    let rows = array(&p["records"], "probe records")?;
    require(
        rows.len() <= 48 && integer(&c["record_count"], "record count")? == rows.len() as u64,
        "probe count bound",
    )?;
    require(
        route["active"] == true
            && route["trips_switched_en_route"] == 0
            && route["counters"]["enroute_evaluations"] == 0,
        "probe run is not departure-only",
    )?;
    let spec = text(&route["spec"], "route spec")?;
    require(
        spec.split(';').any(|s| s == "enroute=off"),
        "route spec enroute flag",
    )?;
    let update = parameter(spec, "route_update")?;
    let abs = parameter(spec, "route_abs")?;
    let rel = parameter(spec, "route_rel")?;
    require(
        update > 0. && abs > 0. && rel >= 0.,
        "route parameter domain",
    )?;
    let (mut prior, mut retained) = (-1., 0usize);
    let mut ids = BTreeSet::new();
    let mut hour_labels = BTreeSet::new();
    for row in rows {
        let id = integer(&row["trip_id"], "probe trip id")?;
        require(ids.insert(id), "duplicate probe decision trip")?;
        let trip = trips.get(&id).ok_or("probe CSV trip absent")?;
        require(
            trip.id == id && trip.mode == 0 && trip.enroute == 0,
            "probe not an actual departure-only car trip",
        )?;
        let t = finite(&row["decision_time_s"], "decision time")?;
        let info = finite(&row["information_time_s"], "information time")?;
        let age = finite(&row["information_age_s"], "information age")?;
        require(
            t >= prior
                && t >= 0.
                && t < horizon
                && info >= 0.
                && info <= t
                && age == t - info
                && age < update,
            "probe timestamp/order/information causality",
        )?;
        prior = t;
        require(
            t == trip.offered,
            "probe decision does not match actual Offer time",
        )?;
        require(
            row["planned_path_complete"] == true && row["candidate_path_complete"] == true,
            "selected path truncated; complete legality not established",
        )?;
        let planned = path(&row["planned_path_cells"], reg)?;
        retained += planned.len();
        let pc = finite(&row["planned_known_cost_s"], "planned cost")?;
        let delay = finite(&row["planned_known_delay_s"], "planned delay")?;
        let need = finite(&row["required_gain_s"], "required gain")?;
        let chosen = finite(&row["selected_known_cost_s"], "selected cost")?;
        require(
            pc >= 0. && delay >= abs && need == (rel * pc).max(abs),
            "probe evaluated-cost/threshold contract",
        )?;
        let candidate = if row["candidate_path_cells"].is_null() {
            require(
                row["candidate_known_cost_s"].is_null(),
                "candidate cost without candidate path",
            )?;
            None
        } else {
            let cp = path(&row["candidate_path_cells"], reg)?;
            require(
                cp.first() == planned.first() && cp.last() == planned.last(),
                "candidate changed OD endpoints",
            )?;
            let cc = finite(&row["candidate_known_cost_s"], "candidate cost")?;
            require(cc >= 0., "negative candidate cost")?;
            retained += cp.len();
            Some((cc, cp))
        };
        let decision = text(&row["decision"], "decision")?;
        let switched = decision == "switched";
        let original_tag = integer(&row["planned_tag"], "planned tag")?;
        let selected_tag = integer(&row["selected_tag"], "selected tag")?;
        require(
            selected_tag == trip.final_tag,
            "selected tag differs from final departure-only trip",
        )?;
        if switched {
            let (cc, cp) = candidate
                .as_ref()
                .ok_or("switch without an evaluated candidate")?;
            require(
                pc - cc >= need - 1e-9
                    && *cp != planned
                    && chosen == *cc
                    && selected_tag != original_tag
                    && trip.dep_switch == 1,
                "switch did not satisfy actual gain/path/tag rule",
            )?;
        } else {
            require(
                chosen == pc && selected_tag == original_tag && trip.dep_switch == 0,
                "kept route was changed",
            )?;
            match decision {
                "kept_no_candidate_within_gain_bound" => {
                    require(candidate.is_none(), "no-candidate decision has candidate")?
                }
                "kept_insufficient_gain_or_same_path" => {
                    let (cc, cp) = candidate.as_ref().ok_or("missing rejected candidate")?;
                    require(
                        pc - cc < need - 1e-9 || *cp == planned,
                        "rejected candidate meets gain and differs",
                    )?;
                }
                "kept_candidate_storage_rejected" => {
                    require(candidate.is_some(), "missing storage-rejected candidate")?
                }
                "kept_same_interned_route" => {
                    let (_, cp) = candidate.as_ref().ok_or("missing same-route candidate")?;
                    require(*cp == planned, "same-route decision has different path")?;
                }
                _ => return Err(format!("unknown actual route decision {decision}")),
            }
        }
        let labels = array(&row["selected_for"], "selection labels")?;
        require(
            !labels.is_empty() && labels.len() <= 2,
            "probe selection-label count",
        )?;
        let hour = (t / 3600.).floor() as u64;
        for label in labels {
            let label = text(label, "selection label")?;
            require(
                matches!(label, "first_evaluation_in_hour" | "first_switch_in_hour")
                    && (label != "first_switch_in_hour" || switched)
                    && hour_labels.insert((hour, label.to_owned())),
                "duplicate or inconsistent hourly selection label",
            )?;
        }
        let out = &row["ex_post"];
        let finite_opt = |x: f64| x.is_finite().then_some(x);
        let road = trip.exit.is_finite() && trip.exit <= horizon;
        let complete = trip.complete.is_finite() && trip.complete <= horizon;
        nullable(&out["release_s"], finite_opt(trip.release), "release_s")?;
        nullable(&out["offered_s"], finite_opt(trip.offered), "offered_s")?;
        nullable(
            &out["road_exit_s"],
            road.then_some(trip.exit),
            "road_exit_s",
        )?;
        nullable(
            &out["completion_s"],
            complete.then_some(trip.complete),
            "completion_s",
        )?;
        nullable(
            &out["scheduled_completion_s"],
            finite_opt(trip.complete),
            "scheduled_completion_s",
        )?;
        nullable(
            &out["road_offer_to_exit_s"],
            road.then_some(trip.exit - trip.offered),
            "road_offer_to_exit_s",
        )?;
        nullable(
            &out["release_to_completion_s"],
            complete.then_some(trip.complete - trip.release),
            "release_to_completion_s",
        )?;
        nullable(
            &out["road_prediction_error_s"],
            road.then_some(trip.exit - trip.offered - chosen),
            "road_prediction_error_s",
        )?;
        require(
            out["road_exit_observed"] == road
                && out["completion_observed"] == complete
                && out["final_route_tag"] == trip.final_tag
                && finite(&out["observation_horizon_s"], "outcome horizon")? == horizon,
            "probe observed/censored flags or final tag differ",
        )?;
        require(
            out["censoring"]
                == if road {
                    "road_duration_observed"
                } else {
                    "right_censored_at_horizon"
                },
            "probe censoring differs",
        )?;
    }
    require(
        integer(&c["retained_path_cells"], "retained cells")? == retained as u64,
        "probe retained-path count",
    )?;
    Ok(
        json!({"records_checked":rows.len(),"legal_paths_and_OD_checked":true,"actual_trip_CSV_outcomes_checked":true,
        "known_cost_gain_rule_checked":true,"counter_coverage_checked":true,"instantaneous_reference_cost_s":null,
        "selection_validation_scope":"one consistent unique label per hourly slot; firstness follows the separately tested native selection implementation, not the outcome CSV",
        "retained_path_cells":retained}),
    )
}
fn stream_end(dir: &Path, receipt: &Value, files: &mut BTreeMap<PathBuf, Value>) -> Result<()> {
    let p = dir.join("stream.jsonl");
    require(
        fs::metadata(&p)
            .map_err(|e| format!("{}: {e}", p.display()))?
            .len()
            <= 64 * 1024 * 1024,
        "stream exceeds64MiB",
    )?;
    let data = fs::read(&p).map_err(|e| e.to_string())?;
    require(data.last() == Some(&b'\n'), "stream lacks final newline")?;
    let last = data
        .split(|b| *b == b'\n')
        .filter(|l| !l.is_empty())
        .next_back()
        .ok_or("empty stream")?;
    let end: Value = serde_json::from_slice(last).map_err(|e| e.to_string())?;
    require(
        end["kind"] == "end"
            && end["schema"] == "metroflow_qim_stream_v1"
            && end["time_s"] == receipt["time_s"]
            && end["frames"] == receipt["stream"]["frames"],
        "stream terminal schema/horizon/frame count",
    )?;
    require(
        end["receipt_sha256"] == file_sha(&dir.join("day.json"))?,
        "stream terminal receipt binding",
    )?;
    let t = finite(&receipt["time_s"], "receipt time")?;
    require(
        end["state_sha256"] == digest_at(receipt, t)?["sha256"],
        "stream terminal state binding",
    )?;
    files.insert(p, json!({"sha256":crate::sha(&data),"bytes":data.len()}));
    Ok(())
}
pub fn command(args: &[String]) -> Result<Value> {
    require(
        args.len() == 3,
        "usage: metroflow qim-review-validate NEW_RUNS_ROOT OLD_CAMPAIGN_ROOT OUTPUT_JSON",
    )?;
    let start = Instant::now();
    let newroot = Path::new(&args[0]);
    let oldroot = Path::new(&args[1]);
    let output = Path::new(&args[2]);
    require(!output.exists(), "Q05 validation output must be new")?;
    let mut files = BTreeMap::new();
    let mut arms = Vec::new();
    let mut native_sha = None;
    for (name, oldname) in [("baseline", "witness_h0a0"), ("detour", "witness_h1a0")] {
        let newdir = newroot.join(name);
        let olddir = oldroot.join(oldname).join("epoch_0");
        let current = read(&newdir.join("day.json"), &mut files)?;
        let prior = read(&olddir.join("day/day.json"), &mut files)?;
        let manifest = read(&olddir.join("balanced/manifest.json"), &mut files)?;
        file_record(&olddir.join("balanced/mm.json"), &mut files)?;
        require(
            current["schema"] == "metroflow_qim_receipt_v1"
                && prior["schema"] == current["schema"]
                && finite(&current["time_s"], "full horizon")? == 86400.
                && finite(&prior["time_s"], "prior horizon")? == 86400.,
            "paired native full-day receipt shape",
        )?;
        let msha = file_sha(&olddir.join("balanced/manifest.json"))?;
        require(
            current["manifest_sha256"] == msha && prior["manifest_sha256"] == msha,
            "same immutable manifest binding",
        )?;
        for k in [
            "model_identity",
            "run_spec",
            "original_identity",
            "admission",
            "replica_scale",
            "road_law",
            "wave_speed_m_s",
            "step_s",
            "threads",
        ] {
            same(&current, &prior, k)?;
        }
        require(
            current["threads"] == 1 && current["replica_scale"] == 1,
            "paired thread/replica domain",
        )?;
        let exe = hash(&current["executable_sha256"], "new executable SHA")?;
        if let Some(old) = &native_sha {
            require(old == &exe, "paired producer binaries differ")?;
        } else {
            native_sha = Some(exe);
        }
        let science = compare_science(&current, &prior)?;
        let anchor = digest_at(&current, 28800.)?;
        require(
            anchor == digest_at(&prior, 28800.)?,
            "complete28800s digest object differs",
        )?;
        require(
            digest_at(&current, 86400.)? == digest_at(&prior, 86400.)?,
            "final canonical digest/census differs",
        )?;
        let newcsv = newdir.join("trips.csv");
        let oldcsv = olddir.join("day/trips.csv");
        let csvsha = file_record(&newcsv, &mut files)?;
        require(
            csvsha == file_record(&oldcsv, &mut files)?,
            "complete native trip CSV bytes differ",
        )?;
        let rows = array(
            &current["route_probes"]["records"],
            "actual route probes required",
        )?;
        let wanted = rows
            .iter()
            .map(|r| integer(&r["trip_id"], "probe trip"))
            .collect::<Result<BTreeSet<_>>>()?;
        let trips = trip_rows(
            &newcsv,
            &wanted,
            integer(&current["vehicles"]["trips_created"], "trips_created")?,
        )?;
        let checked = probes(&current, &registry(&manifest)?, &trips)?;
        stream_end(&newdir, &current, &mut files)?;
        arms.push(json!({"name":name,"old_arm":oldname,"horizon_s":86400,
            "final_state_sha256":digest_at(&current,86400.)?["sha256"],"anchor_28800_sha256":anchor["sha256"],
            "complete_trip_csv_sha256":csvsha,"same_input_canonical_parity":true,"scientific_comparisons":science,
            "probe_validation":checked,"resources":resources(&current)?,"prior_resources":resources(&prior)?}));
    }
    let baseline = read(&newroot.join("baseline/day.json"), &mut files)?;
    let prefixdir = newroot.join("restart_prefix");
    let resumeddir = newroot.join("restart_resume");
    let prefix = read(&prefixdir.join("day.json"), &mut files)?;
    let resumed = read(&resumeddir.join("day.json"), &mut files)?;
    require(
        prefix["schema"] == "metroflow_qim_receipt_v1"
            && resumed["schema"] == "metroflow_qim_restart_receipt_v1",
        "restart native receipt schema",
    )?;
    for r in [&prefix, &resumed] {
        for k in [
            "manifest_sha256",
            "model_identity",
            "run_spec",
            "admission",
            "replica_scale",
            "road_law",
            "wave_speed_m_s",
            "executable_sha256",
        ] {
            same(r, &baseline, k)?;
        }
    }
    let prefix_binding = canonical_at(&baseline, &prefix, 27000.)?;
    let resume_binding = canonical_at(&baseline, &resumed, 28800.)?;
    let state_path = prefixdir.join("state.bin");
    let state_sha = file_record(&state_path, &mut files)?;
    require(
        prefix["stream_checkpoint"]["sha256"] == state_sha
            && prefix["stream_checkpoint"]["sha256"] == prefix_binding["sha256"]
            && prefix["stream_checkpoint"]["state_bytes"] == prefix_binding["state_bytes"]
            && prefix["stream_checkpoint"]["time_s"] == 27000.
            && fs::metadata(&state_path).map_err(|e| e.to_string())?.len()
                == integer(&prefix_binding["state_bytes"], "checkpoint state bytes")?,
        "prefix checkpoint bytes/hash/time binding",
    )?;
    require(
        resumed["resumed_from_s"] == 27000. && resumed["resumed_state_sha256"] == state_sha,
        "resumed checkpoint binding",
    )?;
    for (r, t) in [(&prefix, 27000.), (&resumed, 28800.)] {
        let d = digest_at(&baseline, t)?;
        require(
            r["road_totals"] == *d.get("totals").ok_or("full anchor lacks road totals")?
                && r["road_ledger_by_class"]
                    == *d.get("ledger").ok_or("full anchor lacks road ledger")?,
            "restart road totals/typed ledger differ from uninterrupted anchor",
        )?;
    }
    stream_end(&prefixdir, &prefix, &mut files)?;
    for (p, record) in &files {
        require(
            file_sha(p)? == text(&record["sha256"], "recorded file SHA")?,
            &format!("consumed input changed: {}", p.display()),
        )?;
    }
    let report = json!({"schema":"metroflow_q05_native_validation_v1","status":"VERIFIED",
        "same_input_canonical_parity":true,"arms":2,"arm_checks":arms,"restart_parity":true,
        "producer_executable_sha256":native_sha,
        "restart":{"prefix":prefix_binding,"resume":resume_binding,"checkpoint_sha256":state_sha,
            "road_totals_and_typed_ledger_exact":true,"remaining_model_fields_covered_by_canonical_state_identity":true,
            "unavailable_intermediate_reports_not_fabricated":["persons","route_choice","car_travel_time_s"],
            "prefix_resources":resources(&prefix)?,"resume_resources":resources(&resumed)?},
        "consumed_files":files,"consumed_inputs_unchanged":true,"validation_wall_s":start.elapsed().as_secs_f64(),
        "scope":"same-grid immutable-input observer and restart parity plus bounded actual decision observations; no new continuous-time convergence or future-cost oracle claim"});
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut f, &report).map_err(|e| e.to_string())?;
    f.write_all(b"\n")
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn science_fixture() -> Value {
        let mut r = json!({});
        for key in SCIENCE {
            r[key] = json!([1, 2, 3]);
        }
        r["hourly"] = json!((0..24)
            .map(|h| json!({"hour":h,"admissions":h,"wall_s":1.}))
            .collect::<Vec<_>>());
        r
    }
    fn graph() -> Registry {
        registry(&json!({"static":{"link_ids":["o","main","cross","d"],
            "route_arcs":[["o","O","J"],["main","J","K"],["cross","J","K"],["d","K","D"]],
            "allowed_turns":[["o","main"],["o","cross"],["main","d"],["cross","d"]]}}))
        .unwrap()
    }
    fn probe_fixture() -> (Value, BTreeMap<u64, Trip>) {
        let trip = Trip {
            id: 0,
            mode: 0,
            final_tag: 2,
            dep_switch: 1,
            enroute: 0,
            release: 6.,
            offered: 7.,
            exit: 50.,
            complete: 60.,
        };
        let row = json!({"trip_id":0,"decision_time_s":7.,"information_time_s":0.,"information_age_s":7.,
            "planned_tag":1,"selected_tag":2,"planned_known_cost_s":40.,"planned_known_delay_s":10.,
            "candidate_known_cost_s":38.,"selected_known_cost_s":38.,"required_gain_s":1.,
            "planned_path_cells":[0,1,3],"candidate_path_cells":[0,2,3],
            "planned_path_complete":true,"candidate_path_complete":true,"decision":"switched",
            "selected_for":["first_evaluation_in_hour","first_switch_in_hour"],
            "ex_post":{"release_s":6.,"offered_s":7.,"road_exit_s":50.,"completion_s":60.,"scheduled_completion_s":60.,
                "final_route_tag":2,"road_offer_to_exit_s":43.,"release_to_completion_s":54.,
                "road_prediction_error_s":5.,"road_exit_observed":true,"completion_observed":true,
                "observation_horizon_s":100.,"censoring":"road_duration_observed"}});
        let r = json!({"time_s":100.,"route_choice":{"active":true,"trips_switched_en_route":0,
            "spec":"routing=dynamic;route_update=60;route_abs=1;route_rel=0;enroute=off",
            "counters":{"departure_evaluations":1,"departure_switches":1,"enroute_evaluations":0}},
            "route_probes":{"schema":"metroflow_qim_route_probes_v1","diagnostic_only":true,
                "canonical_checkpoint_history_retained":false,"instantaneous_reference_cost_s":null,
                "instantaneous_reference_cost_unavailable_reason":"not measured",
                "coverage":{"recording_started_s":0.,"observed_through_s":100.,"evaluations_seen":1,"switches_seen":1,
                    "outside_supported_day":0,"record_limit":48,"hour_width_s":3600,"path_cell_limit_per_path":20000,
                    "record_count":1,"retained_path_cells":6},"records":[row]}});
        (r, [(0, trip)].into_iter().collect())
    }
    #[test]
    fn science_ignores_only_wall_time_and_requires_optional_presence_parity() {
        let a = science_fixture();
        let mut b = a.clone();
        b["hourly"][2]["wall_s"] = json!(900.);
        assert!(compare_science(&a, &b).is_ok());
        b["hourly"][2]["admissions"] = json!(900);
        assert!(compare_science(&a, &b).is_err());
        let mut b = a.clone();
        b["qim_choice_by_purpose_hour"] = json!([]);
        assert!(compare_science(&a, &b).is_err());
        let mut b = a.clone();
        b.as_object_mut().unwrap().remove("route_choice");
        assert!(compare_science(&a, &b).is_err());
        let mut b = a.clone();
        b["series_per_minute"][0] = json!(99);
        assert!(compare_science(&a, &b).is_err());
    }
    #[test]
    fn digest_requires_unique_ordered_exact_anchor_and_canonical_bytes() {
        let a = json!({"state_digests":[{"time_s":27000.,"sha256":"a".repeat(64),"state_bytes":100},
            {"time_s":28800.,"sha256":"b".repeat(64),"state_bytes":120}]});
        assert!(digest_at(&a, 28800.).is_ok());
        assert!(digest_at(&a, 86400.).is_err());
        let mut bad = a.clone();
        bad["state_digests"][1]["time_s"] = json!(27000.);
        assert!(digest_at(&bad, 27000.).is_err());
        let mut partial = json!({"time_s":28800.,"state_digests":[a["state_digests"][1].clone()]});
        assert!(canonical_at(&a, &partial, 28800.).is_ok());
        partial["state_digests"][0]["state_bytes"] = json!(121);
        assert!(canonical_at(&a, &partial, 28800.).is_err());
    }
    #[test]
    fn probe_checks_reject_illegal_paths_future_information_and_invented_cost() {
        let (r, trips) = probe_fixture();
        let reg = graph();
        assert!(probes(&r, &reg, &trips).is_ok());
        for (pointer, bad) in [
            (
                "/route_probes/records/0/candidate_path_cells",
                json!([0, 1, 2, 3]),
            ),
            ("/route_probes/records/0/information_time_s", json!(8.)),
            (
                "/route_probes/records/0/candidate_known_cost_s",
                json!(39.5),
            ),
            (
                "/route_probes/records/0/ex_post/road_prediction_error_s",
                json!(6.),
            ),
            ("/route_probes/coverage/evaluations_seen", json!(2)),
            ("/route_probes/instantaneous_reference_cost_s", json!(38.)),
            (
                "/route_probes/records/0/planned_path_complete",
                json!(false),
            ),
        ] {
            let mut changed = r.clone();
            *changed.pointer_mut(pointer).unwrap() = bad;
            assert!(
                probes(&changed, &reg, &trips).is_err(),
                "accepted {pointer}"
            );
        }
    }
    #[test]
    fn probe_future_scheduled_completion_is_censored() {
        let (mut r, mut trips) = probe_fixture();
        trips.get_mut(&0).unwrap().complete = 200.;
        let e = &mut r["route_probes"]["records"][0]["ex_post"];
        e["scheduled_completion_s"] = json!(200.);
        e["completion_s"] = Value::Null;
        e["release_to_completion_s"] = Value::Null;
        e["completion_observed"] = json!(false);
        assert!(probes(&r, &graph(), &trips).is_ok());
        r["route_probes"]["records"][0]["ex_post"]["completion_s"] = json!(200.);
        assert!(probes(&r, &graph(), &trips).is_err());
    }
    #[test]
    fn trip_csv_requires_complete_unique_ids_and_binds_selected_rows() {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p = std::env::temp_dir().join(format!(
            "metroflow-q05-validator-{}-{nonce}.csv",
            std::process::id()
        ));
        let data=format!("{CSV_HEADER}\n0,1,0,0,0,0,1,0,0,0,0,NaN,NaN,0,0,0,0,NaN\n1,0,0,1,2,0,3,1,0,6,7,50,60,0,1,30,38,7\n");
        fs::write(&p, &data).unwrap();
        let wanted = [1].into_iter().collect();
        let rows = trip_rows(&p, &wanted, 2).unwrap();
        assert_eq!(rows[&1].offered, 7.);
        assert_eq!(rows[&1].complete, 60.);
        assert!(trip_rows(&p, &wanted, 3).is_err());
        fs::write(&p, data.replace("\n1,0,0,1,2,", "\n2,0,0,1,2,")).unwrap();
        assert!(trip_rows(&p, &wanted, 2).is_err());
        fs::remove_file(p).unwrap();
    }
}
