//! Recheck full-day evidence, independently of the simulator, then compare grids.
use metroflow_control::{file_sha, qim_acceptance::refinement, read_json, require, Result};
use serde_json::{json, Value};
use std::{collections::BTreeSet, path::Path};
fn n(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64().ok_or_else(|| format!("invalid {k}"))
}
fn real(v: &Value, k: &str) -> Result<f64> {
    v[k].as_f64()
        .filter(|x| x.is_finite() && *x >= 0.)
        .ok_or_else(|| format!("invalid {k}"))
}
fn rows<'a>(v: &'a Value, k: &str) -> Result<&'a Vec<Value>> {
    v[k].as_array().ok_or_else(|| format!("invalid {k}"))
}
fn check(l: &Value, road: u64) -> Result<Value> {
    require(
        l["schema"] == "metroflow_queue_bound_v1" && l["sample_s"] == 300,
        "invalid observation format",
    )?;
    let mut cells = BTreeSet::new();
    let mut vehicles = BTreeSet::new();
    let mut cycles = vec![];
    let mut add = vec![(0usize, 0usize); 289];
    for c in rows(l, "cycles")? {
        let t = real(c, "first_sample_s")?;
        require(
            t > 0. && t <= 86400. && t % 300. == 0.,
            "invalid witness time",
        )?;
        let e = rows(c, "edges")?;
        require(!e.is_empty(), "empty cycle")?;
        let mut low = u64::MAX;
        for (i, a) in e.iter().enumerate() {
            let src = n(a, "from")?;
            let dest = n(a, "to")?;
            let id = n(a, "vehicle")?;
            require(
                src < u32::MAX as u64
                    && id < u32::MAX as u64
                    && cells.insert(src)
                    && vehicles.insert(id)
                    && dest == n(&e[(i + 1) % e.len()], "from")?,
                "cycle topology or duplicate ID",
            )?;
            low = low.min(src);
            let storage = real(a, "target_storage_m")?;
            let used = n(a, "target_used_m")?;
            let need = n(a, "required_m")?;
            let avail = (storage - used as f64).max(0.) + 1e-9;
            require(
                used <= u32::MAX as u64
                    && used >= n(&e[(i + 1) % e.len()], "required_m")?
                    && need <= 65535
                    && avail < need as f64
                    && n(a, "available_integer_m")? == avail.floor() as u64
                    && a["target_return_queue_empty"] == true,
                "invalid space inequality",
            )?;
        }
        require(low == n(c, "min_cell")?, "cycle label")?;
        let mark = &mut add[t as usize / 300];
        mark.0 += 1;
        mark.1 += e.len();
        cycles.push(json!({"min_cell":low,"time_s":t,"length":e.len()}));
    }
    let samples = rows(l, "samples")?;
    require(samples.len() == 288, "incomplete time series")?;
    let (mut nc, mut ne, mut mass, mut locked) = (0, 0, 0, 0);
    let mut first = Value::Null;
    for (i, r) in samples.iter().enumerate() {
        let t = ((i + 1) * 300) as f64;
        nc += add[i + 1].0;
        ne += add[i + 1].1;
        let b = n(r, "locked_vehicles")?;
        let q = n(r, "locked_cells")?;
        require(
            real(r, "t")? == t
                && n(r, "cycles")? == nc as u64
                && n(r, "cyclic_cells")? == ne as u64
                && q >= ne as u64
                && q >= locked
                && b >= mass
                && b >= q
                && b <= n(r, "on_road")?
                && (b == 0) == (nc == 0)
                && (b == 0) == (q == 0),
            "sample violates graph or inventory",
        )?;
        for k in ["ready_heads", "busy_heads", "red_heads"] {
            require(n(r, k)? <= q, "excess heads")?;
        }
        if first.is_null() && b > 0 {
            first = json!(t);
        }
        mass = b;
        locked = q;
    }
    require(
        n(&samples[287], "on_road")? == road
            && mass == n(l, "locked_end")?
            && l["first_sample_s"] == first,
        "end stock or first time",
    )?;
    Ok(
        json!({"first_sample_s":first,"cycles":cycles,"locked_vehicles":mass,"locked_cells":locked,"cyclic_cells":ne,"on_road":road,"audit_s":real(l,"audit_s")?,"scan_s":real(l,"scan_s")?,"graph_s":real(l,"graph_s")?}),
    )
}
fn one(dir: &Path, group: &str, step: f64) -> Result<(Value, Value)> {
    let d = read_json(&dir.join("day.json"))?;
    let l = read_json(&dir.join("day.locks.json"))?;
    let s = read_json(&dir.join("summary.json"))?;
    let inputs = read_json(&dir.join("inputs.json"))?;
    let exec = read_json(&dir.join("day.execution.json"))?;
    for (key, file) in [
        ("receipt_sha256", "day.json"),
        ("locks_sha256", "day.locks.json"),
        ("launch_sha256", "day.execution.json"),
    ] {
        require(file_sha(&dir.join(file))? == s[key], "file digest mismatch")?;
    }
    let b = &l["binding"];
    let mid = b["manifest_static_identity"].as_str().ok_or("manifest")?;
    require(
        mid.len() == 64
            && d["original_identity"]
                .as_str()
                .and_then(|s| s.split(':').nth(1))
                == Some(mid)
            && b["run_spec"] == d["run_spec"]
            && b["model_identity"] == d["model_identity"]
            && s["group"] == group
            && d["step_s"] == step
            && s["step_s"] == step
            && d["time_s"] == 86400.
            && exec["observed_file_sha256"]["METROFLOW_QIM_QUEUE_CERT"] == s["locks_sha256"]
            && d["executable_sha256"] == exec["sha256"]
            && inputs["manifest_sha256"] == d["manifest_sha256"],
        "binding mismatch",
    )?;
    let h = rows(&d, "state_digests")?;
    require(
        h.len() == 4 && l["digests"] == s["state_sha256"] && rows(&l, "digests")?.len() == 4,
        "digest count",
    )?;
    for (i, t) in [28800., 43200., 64800., 86400.].iter().enumerate() {
        require(
            h[i]["time_s"] == *t
                && h[i]["sha256"] == l["digests"][i]
                && h[i]["sha256"]
                    .as_str()
                    .is_some_and(|x| x.len() == 64 && x.bytes().all(|c| c.is_ascii_hexdigit())),
            "state digest mismatch",
        )?;
    }
    if matches!(group, "base" | "gain300") {
        require(
            s["reference_digest_match"] == true && inputs["reference_states"] == l["digests"],
            "baseline mismatch",
        )?;
    }
    let v = &d["vehicles"];
    let mut x = check(&l, n(v, "on_road")?)?;
    let pending = n(v, "pending_entry")?;
    let completed = rows(v, "completed")?
        .iter()
        .map(|a| a.as_u64().ok_or("invalid completion"))
        .sum::<std::result::Result<u64, _>>()?;
    require(
        completed
            .checked_add(pending)
            .and_then(|a| a.checked_add(n(v, "on_road").ok()?))
            == Some(n(v, "trips_created")?),
        "unbalanced vehicle ledger",
    )?;
    let trips = n(&d["integerization"], "car_vehicles_integer")?;
    let cars = n(
        &d["car_travel_time_s"]["outward_release_to_completion"],
        "count",
    )?;
    require(trips == 28613 && cars <= trips, "outward accounting")?;
    x["outward_unfinished"] = json!(trips - cars);
    x["pending_entry"] = json!(pending);
    x["transit_completed"] = d["multimodal"]["by_mode"]["transit"]["completed"].clone();
    x["peak_rss_bytes"] = d["peak_rss_bytes"].clone();
    x["receipt"] = s;
    x["city_identity"] = b["city_identity"].clone();
    x["executable_sha256"] = d["executable_sha256"].clone();
    Ok((d, x))
}
fn main() -> Result<()> {
    let a: Vec<_> = std::env::args().collect();
    require(
        a.len() >= 3,
        "usage: metroflow-queue-report RUN_ROOT GROUP...",
    )?;
    let mut result = json!({});
    let mut ident = None;
    for g in &a[2..] {
        require(
            matches!(g.as_str(), "base" | "gain300" | "causal" | "anchors")
                && result.get(g).is_none(),
            "invalid group",
        )?;
        let dir = Path::new(&a[1]).join(format!("{g}-pair")).join(g);
        let (c, x) = one(&dir.join("coarse"), g, 1.25)?;
        let (f, y) = one(&dir.join("fine"), g, 0.625)?;
        for item in [&x, &y] {
            let key = (&item["city_identity"], &item["executable_sha256"]);
            let current = json!(key);
            require(
                ident.get_or_insert(current.clone()) == &current,
                "mixed city or executable",
            )?;
        }
        result[g] = json!({"coarse":x,"fine":y,"refinement":refinement(&c,&f,63884.,24)?});
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}
